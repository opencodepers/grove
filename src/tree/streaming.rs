//! Streaming large forests: tile visibility, tile residency and tile-by-tile
//! export.
//!
//! A large forest is split into square stream tiles. Only the tiles that meet
//! the camera view hold meshes; an edit touches the tiles under the brush, and
//! an export walks the tiles one at a time so no more than one tile's trees
//! are alive in memory at once.

use crate::tree::forest::{ForestCamera, ForestParams, TreeInstance};
use crate::tree::paint::PaintStroke;
use glam::Vec3;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Default side of one stream tile, in meters.
pub const TILE_SIZE: f32 = 32.0;
/// Default distance from the camera beyond which tiles are not built.
pub const DEFAULT_VIEW_DISTANCE: f32 = 400.0;
/// Largest tree count a streaming forest allows.
pub const MAX_STREAM_COUNT: u32 = 200_000;
/// Largest area side a streaming forest allows, in meters (10 km covers
/// 100 km²).
pub const MAX_STREAM_AREA: f32 = 10_000.0;

/// Streaming settings of a large forest. Off by default, so old forests keep
/// the single-list scatter.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Streaming {
    /// Build and draw only the tiles in view.
    pub on: bool,
    /// Side of one stream tile, in meters.
    pub tile_size: f32,
    /// Camera distance beyond which a tile is not built, in meters.
    pub view_distance: f32,
}

impl Default for Streaming {
    fn default() -> Self {
        Self {
            on: false,
            tile_size: TILE_SIZE,
            view_distance: DEFAULT_VIEW_DISTANCE,
        }
    }
}

impl Streaming {
    pub const TILE_SIZE_RANGE: std::ops::RangeInclusive<f32> = 8.0..=64.0;
    pub const VIEW_DISTANCE_RANGE: std::ops::RangeInclusive<f32> = 50.0..=2000.0;

    /// Keep every value inside the ranges the controls allow.
    pub fn clamped(&self) -> Self {
        Self {
            on: self.on,
            tile_size: if self.tile_size.is_finite() {
                self.tile_size
                    .clamp(*Self::TILE_SIZE_RANGE.start(), *Self::TILE_SIZE_RANGE.end())
            } else {
                TILE_SIZE
            },
            view_distance: if self.view_distance.is_finite() {
                self.view_distance.clamp(
                    *Self::VIEW_DISTANCE_RANGE.start(),
                    *Self::VIEW_DISTANCE_RANGE.end(),
                )
            } else {
                DEFAULT_VIEW_DISTANCE
            },
        }
    }

    /// True when both settings are the defaults, so the field is skipped in
    /// saved files.
    pub fn is_default(&self) -> bool {
        let value = self.clamped();
        value == Self::default()
    }
}

fn valid_tile_size(tile_size: f32) -> f32 {
    if tile_size.is_finite() && tile_size > 0.0 {
        tile_size
    } else {
        TILE_SIZE
    }
}

/// The stream tile a ground position belongs to.
pub fn tile_key(position: [f32; 2], tile_size: f32) -> (i32, i32) {
    let size = valid_tile_size(tile_size);
    (
        (position[0] / size).floor() as i32,
        (position[1] / size).floor() as i32,
    )
}

/// The ground rectangle one tile covers: minimum `[x, z]` and maximum `[x, z]`.
pub fn tile_bounds(key: (i32, i32), tile_size: f32) -> ([f32; 2], [f32; 2]) {
    let size = valid_tile_size(tile_size);
    (
        [key.0 as f32 * size, key.1 as f32 * size],
        [(key.0 as f32 + 1.0) * size, (key.1 as f32 + 1.0) * size],
    )
}

/// Split a flat instance list into stream tiles, keeping the order inside
/// each tile. The map is ordered by tile key and then by list order.
pub fn tiles_from_instances(
    instances: impl IntoIterator<Item = TreeInstance>,
    tile_size: f32,
) -> BTreeMap<(i32, i32), Vec<TreeInstance>> {
    let size = valid_tile_size(tile_size);
    let mut tiles: BTreeMap<(i32, i32), Vec<TreeInstance>> = BTreeMap::new();
    for tree in instances {
        tiles
            .entry(tile_key(tree.position, size))
            .or_default()
            .push(tree);
    }
    tiles
}

/// Number of tiles that hold at least one tree.
pub fn tile_count(tiles: &BTreeMap<(i32, i32), Vec<TreeInstance>>) -> usize {
    tiles.len()
}

/// Number of trees in every tile.
pub fn instance_count(tiles: &BTreeMap<(i32, i32), Vec<TreeInstance>>) -> usize {
    tiles.values().map(Vec::len).sum()
}

/// The six planes of a camera view, with a point inside when every plane
/// value is zero or positive.
#[derive(Clone, Copy, Debug)]
struct Frustum {
    planes: [[f32; 4]; 6],
    eye: Vec3,
    far: f32,
}

impl Frustum {
    /// Build the view frustum from the eye, the look-at target, the vertical
    /// field of view, the aspect ratio and the near and far planes.
    fn look_at(
        eye: Vec3,
        target: Vec3,
        fov_degrees: f32,
        aspect: f32,
        near: f32,
        far: f32,
    ) -> Option<Self> {
        let direction = target - eye;
        if direction.length_squared() < 1e-8 {
            return None;
        }
        let up = if direction.normalize().cross(Vec3::Y).length_squared() < 1e-8 {
            Vec3::Z
        } else {
            Vec3::Y
        };
        let view = glam::Mat4::look_at_rh(eye, target, up);
        let proj = glam::Mat4::perspective_rh(
            fov_degrees.clamp(1.0, 179.0).to_radians(),
            aspect.clamp(0.01, 100.0),
            near.max(0.001),
            far.max(near.max(0.001) + 0.001),
        );
        let clip = proj * view;
        let r0 = clip.row(0);
        let r1 = clip.row(1);
        let r2 = clip.row(2);
        let r3 = clip.row(3);
        let add = |a: glam::Vec4, b: glam::Vec4, sign: f32| {
            [
                a.x + sign * b.x,
                a.y + sign * b.y,
                a.z + sign * b.z,
                a.w + sign * b.w,
            ]
        };
        // glam's perspective_rh maps depth to 0..1: the near plane is z >= 0
        // and the far plane is w - z >= 0.
        let planes = [
            add(r3, r0, 1.0),
            add(r3, r0, -1.0),
            add(r3, r1, 1.0),
            add(r3, r1, -1.0),
            [r2.x, r2.y, r2.z, r2.w],
            add(r3, r2, -1.0),
        ];
        Some(Self { planes, eye, far })
    }

    /// True when the box meets the frustum and sits within `far` of the eye.
    fn intersects(&self, min: [f32; 3], max: [f32; 3]) -> bool {
        let nearest = Vec3::new(
            self.eye.x.clamp(min[0], max[0]),
            self.eye.y.clamp(min[1], max[1]),
            self.eye.z.clamp(min[2], max[2]),
        );
        if nearest.distance(self.eye) > self.far {
            return false;
        }
        let corners = [
            [min[0], min[1], min[2]],
            [min[0], min[1], max[2]],
            [min[0], max[1], min[2]],
            [min[0], max[1], max[2]],
            [max[0], min[1], min[2]],
            [max[0], min[1], max[2]],
            [max[0], max[1], min[2]],
            [max[0], max[1], max[2]],
        ];
        for plane in &self.planes {
            // A box is outside a plane when every corner is outside it.
            let mut any_inside = false;
            for corner in &corners {
                let value =
                    plane[0] * corner[0] + plane[1] * corner[1] + plane[2] * corner[2] + plane[3];
                if value >= 0.0 {
                    any_inside = true;
                    break;
                }
            }
            if !any_inside {
                return false;
            }
        }
        true
    }
}

/// True when the axis-aligned box meets the camera frustum and sits within
/// `far` of the eye. The camera looks at `target` from `eye`.
#[allow(clippy::too_many_arguments)]
pub fn tile_in_view(
    eye: Vec3,
    target: Vec3,
    fov_degrees: f32,
    aspect: f32,
    near: f32,
    far: f32,
    min: [f32; 3],
    max: [f32; 3],
) -> bool {
    match Frustum::look_at(eye, target, fov_degrees, aspect, near, far) {
        Some(frustum) => frustum.intersects(min, max),
        // A camera sitting on its target has no direction: keep the distance
        // test only so nothing nearby vanishes.
        None => {
            let nearest = Vec3::new(
                eye.x.clamp(min[0], max[0]),
                eye.y.clamp(min[1], max[1]),
                eye.z.clamp(min[2], max[2]),
            );
            nearest.distance(eye) <= far
        }
    }
}

/// The vertical box of one tile: its ground heights plus room for the trunk
/// and crown above and the roots below. A tile on a hill or under tall trees
/// stays inside its box.
fn tile_vertical_range(instances: &[TreeInstance]) -> (f32, f32) {
    let mut low = f32::INFINITY;
    let mut high = f32::NEG_INFINITY;
    for tree in instances {
        low = low.min(tree.ground_height);
        high = high.max(tree.ground_height);
    }
    if !low.is_finite() || !high.is_finite() {
        return (-10.0, 150.0);
    }
    (low - 10.0, high + 150.0)
}

/// Every tile that meets the camera view inside its view distance. Tiles
/// behind the camera, off to the sides or beyond the view distance hold no
/// meshes. The result is ordered by tile key.
pub fn visible_tiles(
    camera: &ForestCamera,
    streaming: &Streaming,
    tiles: &BTreeMap<(i32, i32), Vec<TreeInstance>>,
    aspect: f32,
) -> BTreeSet<(i32, i32)> {
    let streaming = streaming.clamped();
    let mut visible = BTreeSet::new();
    let frustum = Frustum::look_at(
        camera.eye,
        Vec3::new(0.0, 2.0, 0.0),
        camera.fov_degrees,
        aspect,
        0.1,
        streaming.view_distance,
    );
    for (key, instances) in tiles {
        let (min, max) = tile_bounds(*key, streaming.tile_size);
        let (y_low, y_high) = tile_vertical_range(instances);
        let box_min = [min[0], y_low, min[1]];
        let box_max = [max[0], y_high, max[1]];
        let seen = match &frustum {
            Some(frustum) => frustum.intersects(box_min, box_max),
            None => tile_in_view(
                camera.eye,
                Vec3::new(0.0, 2.0, 0.0),
                camera.fov_degrees,
                aspect,
                0.1,
                streaming.view_distance,
                box_min,
                box_max,
            ),
        };
        if seen {
            visible.insert(*key);
        }
    }
    visible
}

/// Every tree of the given tiles, in tile key order then list order.
pub fn instances_in_tiles(
    tiles: &BTreeMap<(i32, i32), Vec<TreeInstance>>,
    visible: &BTreeSet<(i32, i32)>,
) -> Vec<TreeInstance> {
    let mut out = Vec::new();
    for key in visible {
        if let Some(list) = tiles.get(key) {
            out.extend_from_slice(list);
        }
    }
    out
}

/// What one visibility update did: which tiles entered and left the resident
/// set, and the tile and tree counts after the update.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StreamingStep {
    pub entered: Vec<(i32, i32)>,
    pub left: Vec<(i32, i32)>,
    pub resident_tiles: usize,
    pub total_tiles: usize,
    pub resident_trees: usize,
    pub total_trees: usize,
}

/// The tile index of a streaming forest and the tiles that currently hold
/// meshes. The index holds plain instances (positions, seeds, species); meshes
/// are built only for the resident tiles.
#[derive(Clone, Debug, Default)]
pub struct StreamingForest {
    tiles: BTreeMap<(i32, i32), Vec<TreeInstance>>,
    resident: BTreeSet<(i32, i32)>,
    tile_size: f32,
}

fn tree_identity(tree: &TreeInstance) -> (u32, u64) {
    (tree.index, tree.seed_offset)
}

impl StreamingForest {
    /// Index the whole forest and leave no tile resident.
    pub fn new(forest: &ForestParams) -> Self {
        let forest = forest.clamped();
        let tile_size = forest.streaming.tile_size;
        let tiles = tiles_from_instances(crate::tree::forest::instances(&forest), tile_size);
        Self {
            tiles,
            resident: BTreeSet::new(),
            tile_size,
        }
    }

    /// Index from an existing tile map.
    pub fn from_tiles(tiles: BTreeMap<(i32, i32), Vec<TreeInstance>>, tile_size: f32) -> Self {
        Self {
            tiles,
            resident: BTreeSet::new(),
            tile_size,
        }
    }

    /// Index the forest again (after a layout edit).
    pub fn rebuild(&mut self, forest: &ForestParams) {
        let forest = forest.clamped();
        self.tile_size = forest.streaming.tile_size;
        self.tiles = tiles_from_instances(crate::tree::forest::instances(&forest), self.tile_size);
        self.resident.retain(|key| self.tiles.contains_key(key));
    }

    /// Keep only the given tiles resident. Returns the tiles that entered
    /// and left, and the counts after the update.
    pub fn update_visibility(&mut self, visible: BTreeSet<(i32, i32)>) -> StreamingStep {
        let visible: BTreeSet<(i32, i32)> = visible
            .into_iter()
            .filter(|key| self.tiles.contains_key(key))
            .collect();
        let entered: Vec<(i32, i32)> = visible.difference(&self.resident).copied().collect();
        let left: Vec<(i32, i32)> = self.resident.difference(&visible).copied().collect();
        self.resident = visible;
        StreamingStep {
            entered,
            left,
            resident_tiles: self.resident.len(),
            total_tiles: self.tiles.len(),
            resident_trees: self.resident_trees(),
            total_trees: self.total_trees(),
        }
    }

    /// Keep only the tiles the camera sees at `aspect` (width / height).
    /// This is the per-frame visibility update of the streaming viewport.
    pub fn update_for_camera(
        &mut self,
        camera: &ForestCamera,
        streaming: &Streaming,
        aspect: f32,
    ) -> StreamingStep {
        let visible = visible_tiles(camera, streaming, &self.tiles, aspect);
        self.update_visibility(visible)
    }

    /// Every instance of the resident tiles.
    pub fn visible_instances(&self) -> Vec<TreeInstance> {
        instances_in_tiles(&self.tiles, &self.resident)
    }

    /// The resident tile keys.
    pub fn resident(&self) -> &BTreeSet<(i32, i32)> {
        &self.resident
    }

    /// The full tile index, including tiles with no meshes.
    pub fn tiles(&self) -> &BTreeMap<(i32, i32), Vec<TreeInstance>> {
        &self.tiles
    }

    pub fn tile_size(&self) -> f32 {
        self.tile_size
    }

    pub fn total_tiles(&self) -> usize {
        self.tiles.len()
    }

    pub fn resident_tiles(&self) -> usize {
        self.resident.len()
    }

    pub fn total_trees(&self) -> usize {
        instance_count(&self.tiles)
    }

    pub fn resident_trees(&self) -> usize {
        self.resident
            .iter()
            .filter_map(|key| self.tiles.get(key))
            .map(Vec::len)
            .sum()
    }

    /// Replace only the tiles an edit changed. Tiles not listed are not read
    /// or written. Returns the tiles whose tree list is new.
    pub fn apply_tiles(
        &mut self,
        changed: BTreeMap<(i32, i32), Vec<TreeInstance>>,
    ) -> Vec<(i32, i32)> {
        let mut touched = Vec::new();
        for (key, list) in changed {
            if self.tiles.get(&key) == Some(&list) {
                continue;
            }
            let empty = list.is_empty();
            if empty {
                self.tiles.remove(&key);
                self.resident.remove(&key);
            } else {
                self.tiles.insert(key, list);
            }
            touched.push(key);
        }
        touched
    }

    /// Apply one paint stroke to the stream tiles the brush meets. Only the
    /// stream tiles under the brush are read and written; every other tile
    /// keeps its exact tree list. Returns the stream tiles whose trees
    /// changed. Painted trees keep their identity `(index, seed_offset)`, so
    /// a replay, a reload and a second call give the same tiles.
    pub fn apply_stroke(&mut self, forest: &ForestParams, stroke: &PaintStroke) -> Vec<(i32, i32)> {
        if stroke.points.is_empty() {
            return Vec::new();
        }
        let forest = forest.clamped();
        let tile_size = self.tile_size;
        let half_width = forest.width * 0.5;
        let half_depth = forest.depth * 0.5;
        let mut min_x = f32::INFINITY;
        let mut max_x = f32::NEG_INFINITY;
        let mut min_z = f32::INFINITY;
        let mut max_z = f32::NEG_INFINITY;
        for point in &stroke.points {
            min_x = min_x.min(point[0] - stroke.radius);
            max_x = max_x.max(point[0] + stroke.radius);
            min_z = min_z.min(point[1] - stroke.radius);
            max_z = max_z.max(point[1] + stroke.radius);
        }
        min_x = min_x.max(-half_width);
        max_x = max_x.min(half_width);
        min_z = min_z.max(-half_depth);
        max_z = max_z.min(half_depth);
        if min_x > max_x || min_z > max_z {
            return Vec::new();
        }
        let (min_sx, min_sz) = tile_key([min_x, min_z], tile_size);
        let (max_sx, max_sz) = tile_key([max_x, max_z], tile_size);
        // Guard a very large brush from scanning a huge empty grid: the
        // candidate set is every stream tile in the brush box that already
        // holds trees, plus (for Add) the tiles the brush box covers.
        let mut candidates: BTreeSet<(i32, i32)> = BTreeSet::new();
        for (key, _) in self
            .tiles
            .range((min_sx, i32::MIN)..=(max_sx, i32::MAX))
            .filter(|((_, z), _)| *z >= min_sz && *z <= max_sz)
        {
            candidates.insert(*key);
        }
        if stroke.mode == crate::tree::paint::PaintMode::Add {
            for sx in min_sx..=max_sx {
                for sz in min_sz..=max_sz {
                    candidates.insert((sx, sz));
                }
            }
        }
        if candidates.is_empty() {
            return Vec::new();
        }
        // Paint works on 8 m tiles. Collect the candidate stream tiles as
        // paint tiles so `apply_stroke_to_tiles` sees the same cells a flat
        // forest does, then group the result back into stream tiles.
        let mut working: BTreeMap<(i32, i32), Vec<TreeInstance>> = BTreeMap::new();
        let mut before: BTreeMap<(i32, i32), Vec<TreeInstance>> = BTreeMap::new();
        for key in &candidates {
            if let Some(list) = self.tiles.get(key) {
                before.insert(*key, list.clone());
                for tree in list {
                    let paint_key = crate::tree::paint::tile_key(tree.position);
                    working.entry(paint_key).or_default().push(*tree);
                }
            }
        }
        let changed_paint =
            crate::tree::paint::apply_stroke_to_tiles(&mut working, &forest, stroke);
        if changed_paint.is_empty() {
            return Vec::new();
        }
        let mut grouped: BTreeMap<(i32, i32), Vec<TreeInstance>> = BTreeMap::new();
        for list in working.values() {
            for tree in list {
                grouped
                    .entry(tile_key(tree.position, tile_size))
                    .or_default()
                    .push(*tree);
            }
        }
        let mut changed: BTreeMap<(i32, i32), Vec<TreeInstance>> = BTreeMap::new();
        for key in &candidates {
            let old = before.get(key).cloned().unwrap_or_default();
            let raw = grouped.get(key).cloned().unwrap_or_default();
            if old == raw {
                continue;
            }
            // Keep the kept trees in their original order and append the new
            // painted trees, so an edit never reshuffles the trees of a tile.
            let old_ids: BTreeSet<(u32, u64)> = old.iter().map(tree_identity).collect();
            let raw_ids: BTreeSet<(u32, u64)> = raw.iter().map(tree_identity).collect();
            let mut next: Vec<TreeInstance> = old
                .iter()
                .filter(|tree| raw_ids.contains(&tree_identity(tree)))
                .copied()
                .collect();
            next.extend(
                raw.iter()
                    .filter(|tree| !old_ids.contains(&tree_identity(tree)))
                    .copied(),
            );
            if next != old {
                changed.insert(*key, next);
            }
        }
        if changed.is_empty() {
            return Vec::new();
        }
        self.apply_tiles(changed)
    }
}

/// Browser smoke check for streaming large forests: only visible tiles are
/// resident, a camera move enters and leaves tiles, and a small edit touches
/// one tile. Called by `grove_streaming_smoke_test()`.
pub fn smoke_report() -> String {
    use crate::model::TreeParams;
    use crate::tree::forest::{ForestCamera, ForestParams};
    use crate::tree::paint::{PaintBrush, PaintMode, PaintStroke};

    let mut failures: Vec<String> = Vec::new();
    let params = TreeParams::default();
    let forest = ForestParams {
        count: 2000,
        width: 240.0,
        depth: 240.0,
        spacing: 0.0,
        cluster_strength: 0.0,
        seed: 41,
        streaming: Streaming {
            on: true,
            tile_size: TILE_SIZE,
            view_distance: 120.0,
        },
        ..ForestParams::default()
    };
    let mut streamer = StreamingForest::new(&forest);
    let total_tiles = streamer.total_tiles();
    let total_trees = streamer.total_trees();
    if total_tiles == 0 || total_trees == 0 {
        failures.push("streaming indexed no tile or tree".to_owned());
    }
    let near = ForestCamera::new(glam::Vec3::new(0.0, 24.0, 95.0), 55.0, &params, 3);
    let step = streamer.update_for_camera(&near, &forest.streaming, 16.0 / 9.0);
    if step.resident_tiles == 0 || step.resident_tiles >= total_tiles {
        failures.push(format!(
            "near camera keeps {} of {total_tiles} tiles",
            step.resident_tiles
        ));
    }
    if step.resident_trees == 0 || step.resident_trees >= total_trees {
        failures.push(format!(
            "near camera keeps {} of {total_trees} trees",
            step.resident_trees
        ));
    }
    if streamer.visible_instances() != instances_in_tiles(streamer.tiles(), streamer.resident()) {
        failures.push("resident instances do not match the resident tiles".to_owned());
    }
    let near_resident = streamer.resident().clone();
    let far = ForestCamera::new(glam::Vec3::new(0.0, 30.0, 260.0), 55.0, &params, 3);
    let moved = streamer.update_for_camera(&far, &forest.streaming, 16.0 / 9.0);
    if moved.entered.is_empty() && moved.left.is_empty() {
        failures.push("the camera move changed no tile".to_owned());
    }
    if streamer.resident() == &near_resident {
        failures.push("the resident set did not change on the camera move".to_owned());
    }
    // A small Add dab at the centre of stream tile (0, 0) touches one tile.
    let before_trees = streamer.total_trees();
    let brush = PaintBrush {
        mode: PaintMode::Add,
        radius: 4.0,
        density: 0.3,
        scale: 1.0,
        rotation: 0.0,
        species: 0,
    };
    let stroke = PaintStroke::new(&brush, 77, vec![[16.0, 16.0]]);
    let touched = streamer.apply_stroke(&forest, &stroke);
    let added = streamer.total_trees().saturating_sub(before_trees);
    if touched != vec![(0, 0)] {
        failures.push(format!("a 4 m dab touched stream tiles {touched:?}"));
    }
    if added == 0 {
        failures.push("the paint dab added no tree to the tile".to_owned());
    }
    serde_json::json!({
        "ok": failures.is_empty(),
        "failed": failures,
        "total_tiles": total_tiles,
        "total_trees": total_trees,
        "near_tiles": step.resident_tiles,
        "near_trees": step.resident_trees,
        "far_tiles": moved.resident_tiles,
        "far_trees": moved.resident_trees,
        "touched_tiles": touched,
        "added_trees": added,
    })
    .to_string()
}
