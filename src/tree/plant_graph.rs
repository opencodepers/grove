//! Morphology-neutral plant graph: the versioned topology, organ attachments,
//! surfaces, growth state and traits shared by every Grove plant engine. The
//! graph is separate from render meshes; meshes are built from the engine and
//! from the organ modules attached to graph axes.

use crate::mesh::MeshData;
use crate::model::{PlantForm, TreeParams};
use crate::tree::organs::{
    AttachmentDistribution, HostKind, OrganKind, OrganModule, OrganParams, append_organ,
    find_organ, validate_module,
};
use glam::Vec3;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::f32::consts::TAU;

/// Version of the serialized plant graph. Older files are migrated on load.
pub const PLANT_GRAPH_VERSION: u32 = 1;

/// Which morphology engine produced a graph. Each specialised engine owns one
/// or more plant forms; `PlantForms` stays for the legacy forms whose builders
/// built the earlier library species.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GraphEngine {
    /// The branching recursive tree generator: woody trees and multi-stem
    /// woody shrubs.
    #[serde(alias = "tree")]
    BranchingTree,
    /// The legacy form engine (bush, palm, shrub, ground, flower) kept for
    /// existing species and old files.
    #[serde(alias = "forms")]
    PlantForms,
    /// Grasses and herbaceous tufts.
    #[serde(alias = "grass", alias = "herb")]
    Tuft,
    /// Rosettes: rings of leaves from one low crown.
    Rosette,
    /// Ferns and other frond plants.
    #[serde(alias = "fern")]
    Frond,
    /// Segmented succulents and cacti.
    Succulent,
    /// Vines and climbers.
    #[serde(alias = "climber")]
    Vine,
    /// Rhizomes and stolon spreaders.
    Rhizome,
    /// Aquatic and wetland plants.
    Aquatic,
    /// Colony-like ground cover: mosses and lichens.
    Colony,
}

impl GraphEngine {
    pub const ALL: [GraphEngine; 10] = [
        GraphEngine::BranchingTree,
        GraphEngine::Tuft,
        GraphEngine::Rosette,
        GraphEngine::Frond,
        GraphEngine::Succulent,
        GraphEngine::Vine,
        GraphEngine::Rhizome,
        GraphEngine::Aquatic,
        GraphEngine::Colony,
        GraphEngine::PlantForms,
    ];

    pub fn id(self) -> &'static str {
        match self {
            GraphEngine::BranchingTree => "tree",
            GraphEngine::PlantForms => "forms",
            GraphEngine::Tuft => "tuft",
            GraphEngine::Rosette => "rosette",
            GraphEngine::Frond => "frond",
            GraphEngine::Succulent => "succulent",
            GraphEngine::Vine => "vine",
            GraphEngine::Rhizome => "rhizome",
            GraphEngine::Aquatic => "aquatic",
            GraphEngine::Colony => "colony",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            GraphEngine::BranchingTree => "Branching tree engine",
            GraphEngine::PlantForms => "Plant forms engine (legacy forms)",
            GraphEngine::Tuft => "Tuft engine",
            GraphEngine::Rosette => "Rosette engine",
            GraphEngine::Frond => "Frond engine",
            GraphEngine::Succulent => "Succulent engine",
            GraphEngine::Vine => "Vine engine",
            GraphEngine::Rhizome => "Rhizome engine",
            GraphEngine::Aquatic => "Aquatic engine",
            GraphEngine::Colony => "Colony engine",
        }
    }

    /// The engine that owns a plant form.
    pub fn for_form(form: PlantForm) -> Self {
        match form {
            PlantForm::Tree => GraphEngine::BranchingTree,
            PlantForm::Grass | PlantForm::Herb => GraphEngine::Tuft,
            PlantForm::Rosette => GraphEngine::Rosette,
            PlantForm::Fern => GraphEngine::Frond,
            PlantForm::Succulent => GraphEngine::Succulent,
            PlantForm::Climber | PlantForm::Vine => GraphEngine::Vine,
            PlantForm::Rhizome => GraphEngine::Rhizome,
            PlantForm::Aquatic => GraphEngine::Aquatic,
            PlantForm::Colony => GraphEngine::Colony,
            PlantForm::Bush
            | PlantForm::Palm
            | PlantForm::Shrub
            | PlantForm::Ground
            | PlantForm::Flower => GraphEngine::PlantForms,
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        let wanted = value.trim().to_ascii_lowercase();
        Self::ALL
            .into_iter()
            .find(|engine| engine.id() == wanted || engine.label().to_ascii_lowercase() == wanted)
    }
}

/// The structural role of an axis in the graph.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AxisKind {
    Trunk,
    Stem,
    Branch,
    Root,
    Frond,
    /// A horizontal runner: rhizome or stolon.
    Runner,
    /// A leaf blade axis: grass blade, strap leaf or floating pad.
    Blade,
}

impl AxisKind {
    pub const ALL: [AxisKind; 7] = [
        AxisKind::Trunk,
        AxisKind::Stem,
        AxisKind::Branch,
        AxisKind::Root,
        AxisKind::Frond,
        AxisKind::Runner,
        AxisKind::Blade,
    ];

    pub fn id(self) -> &'static str {
        match self {
            AxisKind::Trunk => "trunk",
            AxisKind::Stem => "stem",
            AxisKind::Branch => "branch",
            AxisKind::Root => "root",
            AxisKind::Frond => "frond",
            AxisKind::Runner => "runner",
            AxisKind::Blade => "blade",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            AxisKind::Trunk => "Trunk",
            AxisKind::Stem => "Stem",
            AxisKind::Branch => "Branch",
            AxisKind::Root => "Root",
            AxisKind::Frond => "Frond",
            AxisKind::Runner => "Runner",
            AxisKind::Blade => "Blade",
        }
    }

    pub fn host(self) -> HostKind {
        match self {
            AxisKind::Trunk => HostKind::Trunk,
            AxisKind::Stem => HostKind::Stem,
            AxisKind::Branch => HostKind::Branch,
            AxisKind::Root => HostKind::Root,
            AxisKind::Frond => HostKind::Frond,
            AxisKind::Runner | AxisKind::Blade => HostKind::Stem,
        }
    }
}

/// One straight or gently curved section of an axis. Element ids are stable
/// for a given engine, plant setup and seed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GraphSegment {
    pub id: String,
    pub index: u32,
    pub start: [f32; 3],
    pub end: [f32; 3],
    pub radius_start: f32,
    pub radius_end: f32,
    /// Growth state of this segment, 0..1 (0 is a bud, 1 is fully grown).
    #[serde(default = "one")]
    pub growth: f32,
}

/// One axis: trunk, stem, branch, root or frond, made of segments.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GraphAxis {
    pub id: String,
    pub kind: AxisKind,
    pub level: u32,
    /// Stable id of the parent axis, if this axis branches from another.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
    pub segments: Vec<GraphSegment>,
    /// Length in metres and base radius in metres, copied out of the segments
    /// so summaries and range checks need no geometry pass.
    pub length: f32,
    pub base_radius: f32,
    #[serde(default = "one")]
    pub growth: f32,
}

impl GraphAxis {
    /// Sample position, tangent and radius at `t` (0..1) along this axis.
    pub fn sample(&self, t: f32) -> Option<(Vec3, Vec3, f32)> {
        if self.segments.is_empty() {
            return None;
        }
        let t = t.clamp(0.0, 1.0) * self.segments.len() as f32;
        let index = (t.floor() as usize).min(self.segments.len() - 1);
        let local = (t - index as f32).clamp(0.0, 1.0);
        let segment = &self.segments[index];
        let start = Vec3::from_array(segment.start);
        let end = Vec3::from_array(segment.end);
        let position = start.lerp(end, local);
        let tangent = (end - start).try_normalize().unwrap_or(Vec3::Y);
        let radius = segment.radius_start + (segment.radius_end - segment.radius_start) * local;
        Some((position, tangent, radius))
    }

    /// Length of one segment, for summaries.
    pub fn segment_lengths(&self) -> Vec<f32> {
        self.segments
            .iter()
            .map(|segment| Vec3::from_array(segment.start).distance(Vec3::from_array(segment.end)))
            .collect()
    }
}

/// A branching relationship between two axes, with the parent segment and the
/// place on it where the child emerges.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BranchLink {
    pub id: String,
    pub parent: String,
    pub child: String,
    pub parent_segment: u32,
    pub t: f32,
    pub angle_degrees: f32,
}

/// One organ placed on an axis segment.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OrganAttachment {
    pub id: String,
    pub kind: OrganKind,
    /// Organ library module or engine default that produced this organ.
    pub module: String,
    pub axis: String,
    pub segment: u32,
    pub t: f32,
    pub position: [f32; 3],
    pub direction: [f32; 3],
    pub size: f32,
    pub width: f32,
    pub material_slot: String,
    /// True when the engine already draws this organ as part of its own mesh;
    /// extra organ modules are drawn from the graph instead.
    #[serde(default)]
    pub engine_geometry: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub params: Option<OrganParams>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<[f32; 3]>,
}

impl OrganAttachment {
    pub fn position_vec(&self) -> Vec3 {
        Vec3::from_array(self.position)
    }

    pub fn direction_vec(&self) -> Vec3 {
        Vec3::from_array(self.direction)
            .try_normalize()
            .unwrap_or(Vec3::Y)
    }
}

/// A material-bearing surface of the plant, separate from any mesh.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlantSurface {
    pub id: String,
    /// Surface role: bark, leaf, petal, fruit, ground.
    pub slot: String,
    /// Pattern name, for example bark type or leaf kind.
    pub pattern: String,
    /// Axes this surface covers. Empty means the whole plant.
    #[serde(default)]
    pub axes: Vec<String>,
    #[serde(default)]
    pub relief: f32,
}

/// Stage of the plant's growth cycle.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GrowthStage {
    Seedling,
    Young,
    Mature,
    Ancient,
}

impl GrowthStage {
    pub fn id(self) -> &'static str {
        match self {
            GrowthStage::Seedling => "seedling",
            GrowthStage::Young => "young",
            GrowthStage::Mature => "mature",
            GrowthStage::Ancient => "ancient",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            GrowthStage::Seedling => "Seedling",
            GrowthStage::Young => "Young",
            GrowthStage::Mature => "Mature",
            GrowthStage::Ancient => "Ancient",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        [Self::Seedling, Self::Young, Self::Mature, Self::Ancient]
            .into_iter()
            .find(|stage| stage.id().eq_ignore_ascii_case(value.trim()))
    }
}

/// Growth state stored with the graph, independent of the render mesh.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GrowthState {
    /// Overall growth amount, 0..1.
    pub growth: f32,
    pub stage: GrowthStage,
    /// Age in years.
    pub age: f32,
    /// Growth vigour, 0..1.
    pub vigour: f32,
    /// Active season name.
    pub season: String,
}

impl Default for GrowthState {
    fn default() -> Self {
        Self {
            growth: 1.0,
            stage: GrowthStage::Mature,
            age: 12.0,
            vigour: 1.0,
            season: "summer".to_owned(),
        }
    }
}

/// A trait value in the graph.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum TraitValue {
    Flag(bool),
    Number(f32),
    Text(String),
}

impl TraitValue {
    pub fn display(&self) -> String {
        match self {
            TraitValue::Flag(value) => value.to_string(),
            TraitValue::Number(value) => format!("{value:.3}"),
            TraitValue::Text(value) => value.clone(),
        }
    }
}

fn one() -> f32 {
    1.0
}

/// The versioned, morphology-neutral plant representation.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlantGraph {
    pub version: u32,
    pub engine: GraphEngine,
    /// Plant form name (`tree`, `grass`, `fern`, ...).
    pub form: String,
    pub axes: Vec<GraphAxis>,
    #[serde(default)]
    pub branch_links: Vec<BranchLink>,
    #[serde(default)]
    pub organs: Vec<OrganAttachment>,
    #[serde(default)]
    pub surfaces: Vec<PlantSurface>,
    #[serde(default)]
    pub growth: GrowthState,
    #[serde(default)]
    pub traits: BTreeMap<String, TraitValue>,
}

/// Simple axis input used by both morphology engines to fill a graph.
#[derive(Clone, Debug)]
pub struct AxisSeed {
    pub kind: AxisKind,
    pub level: u32,
    pub parent: Option<usize>,
    pub spine: Vec<Vec3>,
    pub radii: Vec<f32>,
}

/// Simple organ input used by both morphology engines.
#[derive(Clone, Debug)]
pub struct OrganSeed {
    pub kind: OrganKind,
    pub module: String,
    pub axis: usize,
    pub t: f32,
    pub position: Vec3,
    pub direction: Vec3,
    pub size: f32,
    pub width: f32,
    pub material_slot: String,
    pub color: Option<[f32; 3]>,
}

impl PlantGraph {
    /// Build a graph from engine-neutral axis and organ seeds.
    pub fn from_seeds(
        engine: GraphEngine,
        form: PlantForm,
        params: &TreeParams,
        growth: GrowthState,
        axis_seeds: &[AxisSeed],
        organ_seeds: &[OrganSeed],
    ) -> Self {
        let prefix = engine.id();
        let mut axes = Vec::with_capacity(axis_seeds.len());
        let mut axis_ids = Vec::with_capacity(axis_seeds.len());
        for (index, seed) in axis_seeds.iter().enumerate() {
            let id = format!("axis:{prefix}:{index}");
            axis_ids.push(id.clone());
            let mut segments = Vec::new();
            let spine = &seed.spine;
            if spine.is_empty() {
                continue;
            }
            let radii = &seed.radii;
            let count = spine.len().saturating_sub(1).max(1);
            for segment_index in 0..count {
                let start = spine[segment_index.min(spine.len() - 1)];
                let end = spine[(segment_index + 1).min(spine.len() - 1)];
                if spine.len() == 1 {
                    // A single-point axis gets a tiny upward stub so every
                    // axis still owns a valid, samplable segment.
                    segments.push(GraphSegment {
                        id: format!("seg:{prefix}:{index}:{segment_index}"),
                        index: segment_index as u32,
                        start: start.to_array(),
                        end: (start + Vec3::Y * 0.05).to_array(),
                        radius_start: radii.first().copied().unwrap_or(0.01),
                        radius_end: radii.first().copied().unwrap_or(0.01),
                        growth: 1.0,
                    });
                    break;
                }
                let radius_start = radii
                    .get(segment_index)
                    .or_else(|| radii.first())
                    .copied()
                    .unwrap_or(0.01);
                let radius_end = radii
                    .get(segment_index + 1)
                    .or_else(|| radii.last())
                    .copied()
                    .unwrap_or(radius_start * 0.8);
                segments.push(GraphSegment {
                    id: format!("seg:{prefix}:{index}:{segment_index}"),
                    index: segment_index as u32,
                    start: start.to_array(),
                    end: end.to_array(),
                    radius_start,
                    radius_end,
                    growth: 1.0,
                });
            }
            let length: f32 = segments
                .iter()
                .map(|s| Vec3::from_array(s.start).distance(Vec3::from_array(s.end)))
                .sum();
            let base_radius = segments.first().map(|s| s.radius_start).unwrap_or(0.01);
            axes.push(GraphAxis {
                id,
                kind: seed.kind,
                level: seed.level,
                parent: seed.parent.map(|parent| axis_ids[parent].clone()),
                segments,
                length,
                base_radius,
                growth: 1.0,
            });
        }
        let mut branch_links = Vec::new();
        for (index, seed) in axis_seeds.iter().enumerate() {
            if let Some(parent) = seed.parent.filter(|parent| *parent < axis_seeds.len()) {
                let parent_t = 0.7;
                let segment = axes
                    .get(parent)
                    .and_then(|axis| {
                        if axis.segments.is_empty() {
                            None
                        } else {
                            Some(((axis.segments.len() as f32 - 1.0) * parent_t).round() as u32)
                        }
                    })
                    .unwrap_or(0);
                let parent_sample = axes
                    .get(parent)
                    .and_then(|axis| axis.sample(parent_t))
                    .map(|(_, tangent, _)| tangent)
                    .unwrap_or(Vec3::Y);
                let child_sample = axes
                    .get(index)
                    .and_then(|axis| axis.sample(0.0))
                    .map(|(_, tangent, _)| tangent)
                    .unwrap_or(Vec3::Y);
                let angle = parent_sample
                    .dot(child_sample)
                    .clamp(-1.0, 1.0)
                    .acos()
                    .to_degrees();
                branch_links.push(BranchLink {
                    id: format!("branch:{prefix}:{index}"),
                    parent: axis_ids[parent].clone(),
                    child: axis_ids[index].clone(),
                    parent_segment: segment,
                    t: parent_t,
                    angle_degrees: angle,
                });
            }
        }
        let mut organs = Vec::new();
        let mut organ_counters: BTreeMap<&'static str, u32> = BTreeMap::new();
        for seed in organ_seeds.iter() {
            if seed.axis >= axes.len() {
                continue;
            }
            let kind = seed.kind;
            let counter = organ_counters.entry(kind.id()).or_insert(0);
            let id = format!("organ:{prefix}:{}:{counter}", kind.id());
            *counter += 1;
            let axis = &axes[seed.axis];
            let segment_count = axis.segments.len().max(1) as f32;
            let segment = ((seed.t.clamp(0.0, 1.0) * segment_count).floor() as u32)
                .min(axis.segments.len().saturating_sub(1) as u32);
            let module = if seed.module.trim().is_empty() {
                format!("engine.{}", kind.id())
            } else {
                seed.module.clone()
            };
            organs.push(OrganAttachment {
                id,
                kind,
                module,
                axis: axis.id.clone(),
                segment,
                t: seed.t.clamp(0.0, 1.0),
                position: seed.position.to_array(),
                direction: seed.direction.try_normalize().unwrap_or(Vec3::Y).to_array(),
                size: seed.size.max(0.001),
                width: seed.width.max(0.0),
                material_slot: seed.material_slot.clone(),
                engine_geometry: true,
                params: None,
                color: seed.color,
            });
        }

        let mut graph = Self {
            version: PLANT_GRAPH_VERSION,
            engine,
            form: form_name(form),
            axes,
            branch_links,
            organs,
            surfaces: Vec::new(),
            growth,
            traits: plant_traits(params),
        };
        graph.surfaces = graph.default_surfaces(params);
        graph.attach_modules(&params.organs);
        graph
    }

    fn default_surfaces(&self, params: &TreeParams) -> Vec<PlantSurface> {
        let prefix = self.engine.id();
        let mut surfaces = Vec::new();
        let bark_axes: Vec<String> = self
            .axes
            .iter()
            .filter(|axis| {
                matches!(
                    axis.kind,
                    AxisKind::Trunk
                        | AxisKind::Branch
                        | AxisKind::Stem
                        | AxisKind::Root
                        | AxisKind::Frond
                        | AxisKind::Runner
                )
            })
            .map(|axis| axis.id.clone())
            .collect();
        if !bark_axes.is_empty() {
            surfaces.push(PlantSurface {
                id: format!("surface:{prefix}:bark"),
                slot: "bark".to_owned(),
                pattern: "bark".to_owned(),
                axes: bark_axes,
                relief: params.bark_relief_height,
            });
        }
        let leaf_axes: Vec<String> = {
            let mut ids: Vec<String> = self
                .organs
                .iter()
                .filter(|organ| {
                    matches!(
                        organ.kind,
                        OrganKind::SimpleLeaf
                            | OrganKind::CompoundLeaf
                            | OrganKind::Needle
                            | OrganKind::Scale
                            | OrganKind::GrassBlade
                            | OrganKind::Frond
                    )
                })
                .map(|organ| organ.axis.clone())
                .collect();
            ids.sort();
            ids.dedup();
            ids
        };
        if !leaf_axes.is_empty() {
            surfaces.push(PlantSurface {
                id: format!("surface:{prefix}:leaf"),
                slot: "leaf".to_owned(),
                pattern: format!("{:?}", params.leaf_shape_kind).to_lowercase(),
                axes: leaf_axes,
                relief: params.leaf_vein_relief,
            });
        }
        surfaces
    }

    /// Attach every enabled organ module from the plant parameters to the
    /// graph. The organs keep the module id, parameters and material slot so
    /// they can be edited, saved, exported and rendered from this one graph.
    pub fn attach_modules(&mut self, modules: &[OrganModule]) {
        let prefix = self.engine.id();
        let existing_count = self.organs.len();
        for (module_index, raw) in modules.iter().enumerate() {
            let module = raw.clone();
            if validate_module(&module, module_index).is_err() {
                continue;
            }
            if !module.enabled {
                continue;
            }
            let Ok(def) = module.to_def() else {
                continue;
            };
            let rule = module
                .attachment
                .clone()
                .unwrap_or_else(|| def.attachment.clone());
            let kind = def.kind;
            if kind == OrganKind::Bark {
                // Bark modules become a named surface on matching axes.
                let axes: Vec<String> = self
                    .axes
                    .iter()
                    .filter(|axis| rule.accepts_host(axis.kind.host(), axis.level))
                    .map(|axis| axis.id.clone())
                    .collect();
                if !axes.is_empty() {
                    self.surfaces.push(PlantSurface {
                        id: format!("surface:{prefix}:{}", module.id),
                        slot: module.material_slot.clone(),
                        pattern: module.name.clone(),
                        axes,
                        relief: module.params.width.max(def.params.width),
                    });
                }
                continue;
            }
            let mut candidates: Vec<usize> = self
                .axes
                .iter()
                .enumerate()
                .filter(|(_, axis)| rule.accepts_host(axis.kind.host(), axis.level))
                .map(|(index, _)| index)
                .collect();
            if candidates.is_empty() && rule.hosts.contains(&HostKind::AnyAxis) {
                candidates = (0..self.axes.len()).collect();
            }
            if candidates.is_empty() {
                continue;
            }
            let count = module.params.count.clamp(1, 400) as usize;
            for instance in 0..count {
                let axis_index = candidates[instance % candidates.len()];
                let axis = &self.axes[axis_index];
                let t = match rule.distribution {
                    AttachmentDistribution::Terminal => {
                        0.93 + 0.05 * seeded01(module.params.seed, instance as u32)
                    }
                    AttachmentDistribution::Base => {
                        0.06 + 0.12 * seeded01(module.params.seed, instance as u32)
                    }
                    AttachmentDistribution::Surface => {
                        0.15 + 0.7 * seeded01(module.params.seed, instance as u32)
                    }
                    AttachmentDistribution::Even => {
                        let slot = (instance / candidates.len()) as f32;
                        let slots = (count / candidates.len()).max(1) as f32;
                        ((slot + 0.5) / slots).clamp(0.08, 0.92)
                    }
                    AttachmentDistribution::Spiral => ((instance as f32 * 0.37
                        + 0.19
                        + seeded01(module.params.seed, instance as u32) * 0.18)
                        .fract())
                    .clamp(0.08, 0.92),
                };
                let Some((position, tangent, _)) = axis.sample(t) else {
                    continue;
                };
                let angle = module.params.angle_degrees.to_radians();
                let azimuth = instance as f32 * 2.399_963
                    + seeded01(module.params.seed ^ 0x55, instance as u32) * TAU;
                let up = if tangent.dot(Vec3::Y).abs() > 0.94 {
                    Vec3::Z
                } else {
                    Vec3::Y
                };
                let side = tangent.cross(up).try_normalize().unwrap_or(Vec3::X);
                let normal = side.cross(tangent).try_normalize().unwrap_or(Vec3::Z);
                let radial = side * azimuth.cos() + normal * azimuth.sin();
                let direction = (tangent * angle.cos() + radial * angle.sin())
                    .try_normalize()
                    .unwrap_or(tangent);
                let segment = ((t * axis.segments.len() as f32).floor() as u32)
                    .min(axis.segments.len().saturating_sub(1) as u32);
                let variant = 1.0
                    + (seeded01(module.params.seed, instance as u32) * 2.0 - 1.0)
                        * module.params.variation
                        * 0.2;
                self.organs.push(OrganAttachment {
                    id: format!("organ:{prefix}:{}:{instance}", module.id),
                    kind,
                    module: module.id.clone(),
                    axis: axis.id.clone(),
                    segment,
                    t,
                    position: position.to_array(),
                    direction: direction.to_array(),
                    size: module.params.size * variant,
                    width: module.params.width * variant,
                    material_slot: module.material_slot.clone(),
                    engine_geometry: false,
                    params: Some(module.params.clone()),
                    color: Some(module.params.color),
                });
            }
        }
        let _ = existing_count;
    }

    /// Append organ-module geometry for every graph organ that is not already
    /// drawn by its engine. Both engines use this same output step. LOD 2 and
    /// above skip the extra organ geometry to keep distant levels light.
    pub fn append_organ_meshes(&self, mesh: &mut MeshData, level: usize) -> usize {
        if level >= 2 {
            return 0;
        }
        let before = mesh.triangle_count();
        for (index, organ) in self.organs.iter().enumerate() {
            if organ.engine_geometry {
                continue;
            }
            let Some(params) = &organ.params else {
                continue;
            };
            let axis_pivot = self
                .axes
                .iter()
                .find(|axis| axis.id == organ.axis)
                .and_then(|axis| axis.segments.first())
                .map(|segment| Vec3::from_array(segment.start))
                .unwrap_or(Vec3::ZERO);
            let phase = seeded01(params.seed ^ 0x1234, index as u32) * TAU;
            append_organ(
                mesh,
                organ.kind,
                params,
                organ.position_vec(),
                organ.direction_vec(),
                Vec3::Y,
                axis_pivot,
                phase,
                index as u32,
            );
        }
        mesh.triangle_count().saturating_sub(before)
    }

    /// Same as `append_organ_meshes`, but scales the new vertices with the
    /// engine's growth transform so an attached organ stays on its host.
    pub fn append_organ_meshes_grown(
        &self,
        mesh: &mut MeshData,
        level: usize,
        growth: f32,
    ) -> usize {
        let start = mesh.positions.len();
        let added = self.append_organ_meshes(mesh, level);
        let growth = growth.clamp(0.0, 1.0);
        if added > 0 && growth < 0.999 {
            let height_scale = 0.3 + 0.7 * growth;
            let width_scale = 0.45 + 0.55 * growth;
            for index in start..mesh.positions.len() {
                let p = Vec3::from_array(mesh.positions[index]);
                mesh.positions[index] =
                    Vec3::new(p.x * width_scale, p.y * height_scale, p.z * width_scale).to_array();
                if let Some(pivot) = mesh.pivots.get_mut(index) {
                    let q = Vec3::from_array(*pivot);
                    *pivot = Vec3::new(q.x * width_scale, q.y * height_scale, q.z * width_scale)
                        .to_array();
                }
            }
        }
        added
    }

    /// Validate ids, references, values and version. Returns a readable error
    /// with the offending element id when something is broken.
    pub fn validate(&self) -> Result<(), String> {
        if self.version != PLANT_GRAPH_VERSION {
            return Err(format!(
                "Plant graph version {} is not supported (expected {}).",
                self.version, PLANT_GRAPH_VERSION
            ));
        }
        let mut ids = std::collections::BTreeSet::new();
        for axis in &self.axes {
            if axis.id.trim().is_empty() || !ids.insert(axis.id.clone()) {
                return Err(format!("Duplicate or empty axis id \"{}\".", axis.id));
            }
            if !axis.length.is_finite() || axis.length < 0.0 || !axis.base_radius.is_finite() {
                return Err(format!(
                    "Axis \"{}\" has a non-finite or negative size.",
                    axis.id
                ));
            }
            if axis.segments.is_empty() {
                return Err(format!("Axis \"{}\" has no segments.", axis.id));
            }
            for segment in &axis.segments {
                if segment.id.trim().is_empty() || !ids.insert(segment.id.clone()) {
                    return Err(format!("Duplicate or empty segment id \"{}\".", segment.id));
                }
                for value in segment.start.iter().chain(segment.end.iter()).chain([
                    &segment.radius_start,
                    &segment.radius_end,
                    &segment.growth,
                ]) {
                    if !value.is_finite() {
                        return Err(format!(
                            "Segment \"{}\" has a non-finite value.",
                            segment.id
                        ));
                    }
                }
                if segment.radius_start < 0.0 || segment.radius_end < 0.0 {
                    return Err(format!("Segment \"{}\" has a negative radius.", segment.id));
                }
            }
        }
        let axis_ids: std::collections::BTreeSet<&str> =
            self.axes.iter().map(|axis| axis.id.as_str()).collect();
        for axis in &self.axes {
            if let Some(parent) = &axis.parent {
                if !axis_ids.contains(parent.as_str()) {
                    return Err(format!(
                        "Axis \"{}\" names missing parent axis \"{parent}\".",
                        axis.id
                    ));
                }
            }
        }
        for link in &self.branch_links {
            if link.id.trim().is_empty() || !ids.insert(link.id.clone()) {
                return Err(format!(
                    "Duplicate or empty branch link id \"{}\".",
                    link.id
                ));
            }
            if !axis_ids.contains(link.parent.as_str()) || !axis_ids.contains(link.child.as_str()) {
                return Err(format!("Branch link \"{}\" names a missing axis.", link.id));
            }
            if !link.t.is_finite() || !link.angle_degrees.is_finite() {
                return Err(format!(
                    "Branch link \"{}\" has a non-finite value.",
                    link.id
                ));
            }
        }
        for organ in &self.organs {
            if organ.id.trim().is_empty() || !ids.insert(organ.id.clone()) {
                return Err(format!("Duplicate or empty organ id \"{}\".", organ.id));
            }
            let Some(axis) = self.axes.iter().find(|axis| axis.id == organ.axis) else {
                return Err(format!(
                    "Organ \"{}\" names missing axis \"{}\".",
                    organ.id, organ.axis
                ));
            };
            if organ.segment as usize >= axis.segments.len() {
                return Err(format!(
                    "Organ \"{}\" names segment {} on axis \"{}\" with {} segments.",
                    organ.id,
                    organ.segment,
                    axis.id,
                    axis.segments.len()
                ));
            }
            if !organ.size.is_finite()
                || organ.size <= 0.0
                || !organ.width.is_finite()
                || organ.width < 0.0
                || organ.position.iter().any(|v| !v.is_finite())
                || organ.direction.iter().any(|v| !v.is_finite())
                || !organ.t.is_finite()
            {
                return Err(format!(
                    "Organ \"{}\" has an invalid size or place.",
                    organ.id
                ));
            }
            if organ.params.as_ref().is_some_and(|params| {
                !params.size.is_finite() || !params.size.is_finite() || params.count == 0
            }) {
                return Err(format!("Organ \"{}\" has invalid parameters.", organ.id));
            }
        }
        for surface in &self.surfaces {
            if surface.id.trim().is_empty() || !ids.insert(surface.id.clone()) {
                return Err(format!("Duplicate or empty surface id \"{}\".", surface.id));
            }
            for axis in &surface.axes {
                if !axis_ids.contains(axis.as_str()) {
                    return Err(format!(
                        "Surface \"{}\" names missing axis \"{axis}\".",
                        surface.id
                    ));
                }
            }
            if !surface.relief.is_finite() {
                return Err(format!(
                    "Surface \"{}\" has a non-finite relief.",
                    surface.id
                ));
            }
        }
        if !self.growth.growth.is_finite()
            || !self.growth.age.is_finite()
            || !self.growth.vigour.is_finite()
        {
            return Err("Growth state has a non-finite value.".to_owned());
        }
        for (name, value) in &self.traits {
            if let TraitValue::Number(number) = value {
                if !number.is_finite() {
                    return Err(format!("Trait \"{name}\" is not finite."));
                }
            }
        }
        Ok(())
    }

    /// Migrate an older serialized graph to the current version. Unknown newer
    /// versions are rejected, never silently rewritten.
    pub fn migrate(mut self) -> Result<Self, String> {
        if self.version > PLANT_GRAPH_VERSION {
            return Err(format!(
                "Plant graph version {} is newer than this build supports ({}).",
                self.version, PLANT_GRAPH_VERSION
            ));
        }
        if self.version < PLANT_GRAPH_VERSION {
            // Version 0 was the unversioned draft: it had no surfaces or
            // growth block. Give every older axis a growth value and add the
            // default growth state; ids are kept exactly as they are.
            for axis in &mut self.axes {
                if !axis.growth.is_finite() {
                    axis.growth = 1.0;
                }
                for segment in &mut axis.segments {
                    segment.growth = 1.0;
                }
            }
            if self.surfaces.is_empty() {
                let prefix = self.engine.id();
                if self.axes.iter().any(|axis| axis.kind != AxisKind::Root) {
                    self.surfaces.push(PlantSurface {
                        id: format!("surface:{prefix}:bark"),
                        slot: "bark".to_owned(),
                        pattern: "plated".to_owned(),
                        axes: self
                            .axes
                            .iter()
                            .filter(|axis| axis.kind != AxisKind::Root)
                            .map(|axis| axis.id.clone())
                            .collect(),
                        relief: 0.0,
                    });
                }
            }
            self.version = PLANT_GRAPH_VERSION;
        }
        self.validate()?;
        Ok(self)
    }

    /// Parse JSON and migrate it to the current graph version.
    pub fn from_json(text: &str) -> Result<Self, String> {
        let graph: PlantGraph = serde_json::from_str(text)
            .map_err(|error| format!("Could not read plant graph: {error}"))?;
        graph.migrate()
    }

    pub fn to_json(&self) -> Result<String, String> {
        self.validate()?;
        serde_json::to_string_pretty(self)
            .map_err(|error| format!("Could not write plant graph: {error}"))
    }

    /// Set or replace one trait. Editing traits is shared by both engines.
    pub fn set_trait(&mut self, name: &str, value: TraitValue) {
        self.traits.insert(name.to_owned(), value);
    }

    /// Remove an organ attachment by its stable id.
    pub fn remove_organ(&mut self, id: &str) -> bool {
        let before = self.organs.len();
        self.organs.retain(|organ| organ.id != id);
        self.organs.len() != before
    }

    /// Count organs of one kind.
    pub fn count_kind(&self, kind: OrganKind) -> usize {
        self.organs
            .iter()
            .filter(|organ| organ.kind == kind)
            .count()
    }

    /// Organs by kind, in library order, for the UI and reports.
    pub fn organ_counts(&self) -> Vec<(OrganKind, usize)> {
        let mut counts: BTreeMap<&'static str, (OrganKind, usize)> = BTreeMap::new();
        for kind in OrganKind::ALL {
            counts.insert(kind.id(), (kind, 0));
        }
        for organ in &self.organs {
            if let Some(entry) = counts.get_mut(organ.kind.id()) {
                entry.1 += 1;
            }
        }
        counts
            .into_values()
            .filter(|(_, count)| *count > 0)
            .collect()
    }

    /// True when the graph has axes but no segments, or any other basic
    /// structural gap. Kept separate from validation for quick UI feedback.
    pub fn is_structurally_empty(&self) -> bool {
        self.axes.is_empty() || self.axes.iter().all(|axis| axis.segments.is_empty())
    }

    /// One-line summary used by the UI, CLI and proof tests.
    pub fn summary(&self) -> String {
        format!(
            "{} · {} · {:.2} m · {} axes · {} segments · {} branches · {} organs · {} surfaces · {}",
            self.engine.label(),
            self.form,
            self.axes
                .iter()
                .map(|axis| axis.length)
                .fold(0.0f32, f32::max),
            self.axes.len(),
            self.axes
                .iter()
                .map(|axis| axis.segments.len())
                .sum::<usize>(),
            self.branch_links.len(),
            self.organs.len(),
            self.surfaces.len(),
            self.growth.stage.label(),
        )
    }

    /// JSON summary for the browser smoke test and review tooling.
    pub fn report_json(&self) -> serde_json::Value {
        serde_json::json!({
            "version": self.version,
            "engine": self.engine.id(),
            "engine_label": self.engine.label(),
            "form": self.form,
            "axes": self.axes.len(),
            "segments": self.axes.iter().map(|axis| axis.segments.len()).sum::<usize>(),
            "branch_links": self.branch_links.len(),
            "organs": self.organs.len(),
            "surfaces": self.surfaces.len(),
            "growth": {
                "growth": self.growth.growth,
                "stage": self.growth.stage.id(),
                "age": self.growth.age,
            },
            "traits": self.traits.iter().map(|(k, v)| (k.clone(), v.display())).collect::<BTreeMap<_, _>>(),
            "sample_ids": {
                "axis": self.axes.first().map(|axis| axis.id.clone()),
                "segment": self.axes.first().and_then(|axis| axis.segments.first()).map(|s| s.id.clone()),
                "branch": self.branch_links.first().map(|link| link.id.clone()),
                "organ": self.organs.first().map(|organ| organ.id.clone()),
                "surface": self.surfaces.first().map(|surface| surface.id.clone()),
            },
            "organ_kinds": self.organ_counts().into_iter().map(|(kind, count)| serde_json::json!({"kind": kind.id(), "count": count})).collect::<Vec<_>>(),
        })
    }
}

fn seeded01(seed: u64, index: u32) -> f32 {
    let mut z = seed.wrapping_add((index as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15));
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    (z >> 40) as f32 / (1u64 << 24) as f32
}

/// Form name for the graph.
pub fn form_name(form: PlantForm) -> String {
    match form {
        PlantForm::Tree => "tree",
        PlantForm::Grass => "grass",
        PlantForm::Fern => "fern",
        PlantForm::Bush => "bush",
        PlantForm::Palm => "palm",
        PlantForm::Shrub => "shrub",
        PlantForm::Ground => "ground",
        PlantForm::Flower => "flower",
        PlantForm::Climber => "climber",
        PlantForm::Herb => "herb",
        PlantForm::Rosette => "rosette",
        PlantForm::Succulent => "succulent",
        PlantForm::Vine => "vine",
        PlantForm::Rhizome => "rhizome",
        PlantForm::Aquatic => "aquatic",
        PlantForm::Colony => "colony",
    }
    .to_owned()
}

/// Plant traits stored in the graph, taken from generator settings.
pub fn plant_traits(params: &TreeParams) -> BTreeMap<String, TraitValue> {
    let mut traits = BTreeMap::new();
    traits.insert("form".to_owned(), TraitValue::Text(form_name(params.form)));
    traits.insert(
        "trunk_height".to_owned(),
        TraitValue::Number(params.trunk_height),
    );
    traits.insert(
        "base_radius".to_owned(),
        TraitValue::Number(params.base_radius),
    );
    traits.insert("spread".to_owned(), TraitValue::Number(params.spread));
    // Branching levels and stem counts belong to the branching tree engine.
    // Other forms use their own axis/stem structure and keep the trait list
    // free of tree-only names.
    if params.form == PlantForm::Tree {
        traits.insert(
            "levels".to_owned(),
            TraitValue::Number(params.levels as f32),
        );
        traits.insert("stems".to_owned(), TraitValue::Number(params.stems as f32));
    }
    traits.insert("evergreen".to_owned(), TraitValue::Flag(params.evergreen));
    traits.insert(
        "leaf_shape".to_owned(),
        TraitValue::Text(format!("{:?}", params.leaf_shape_kind).to_lowercase()),
    );
    traits.insert("seed".to_owned(), TraitValue::Number(params.seed as f32));
    traits.insert(
        "lifespan".to_owned(),
        TraitValue::Number(crate::tree::growth::default_lifespan()),
    );
    traits
}

/// Default growth state for a plant setup and growth amount.
pub fn growth_state_for(_params: &TreeParams, growth: f32) -> GrowthState {
    let growth = growth.clamp(0.0, 1.0);
    let stage = if growth < 0.25 {
        GrowthStage::Seedling
    } else if growth < 0.65 {
        GrowthStage::Young
    } else if growth < 0.995 {
        GrowthStage::Mature
    } else if crate::tree::growth::default_lifespan() >= 120.0 {
        GrowthStage::Ancient
    } else {
        GrowthStage::Mature
    };
    GrowthState {
        growth,
        stage,
        age: growth * crate::tree::growth::default_lifespan().max(1.0) * 0.5,
        vigour: growth.sqrt(),
        season: "summer".to_owned(),
    }
}

/// Build a plant graph for a set of parameters using whichever morphology
/// engine the plant form belongs to.
pub fn build_plant_graph(params: &TreeParams) -> PlantGraph {
    build_plant_graph_with_growth(params, GrowthState::default())
}

/// Build a plant graph with an explicit growth state (used by species, scenes
/// and the proof tests).
pub fn build_plant_graph_with_growth(params: &TreeParams, growth: GrowthState) -> PlantGraph {
    let params = params.clamped();
    let engine = crate::tree::morphology::engine_for_form(params.form);
    let mut graph = (engine.build_graph)(&params, growth.growth);
    graph.growth = growth;
    graph
}

/// Build a graph from a serialized params JSON string, for CLI and wasm
/// smoke tests.
pub fn graph_from_params_json(params_json: &str) -> Result<PlantGraph, String> {
    let params: TreeParams = serde_json::from_str(params_json)
        .map_err(|error| format!("Could not read plant parameters: {error}"))?;
    let graph = build_plant_graph(&params);
    graph.validate()?;
    Ok(graph)
}

/// A small proof report used by the browser and CLI diagnostics: builds the
/// same parameters through both engines, checks stable ids, migrates an old
/// draft graph, attaches an organ module and validates the result.
pub fn plant_graph_smoke_report() -> String {
    let mut tree = TreeParams::default();
    tree.trunk_height = 4.2;
    tree.branch_count = 5;
    tree.levels = 2;
    tree.leaf_density = 0.25;
    let tree_a = build_plant_graph(&tree);
    let tree_b = build_plant_graph(&tree);

    let mut grass = TreeParams::default();
    grass.form = PlantForm::Grass;
    grass.trunk_height = 1.2;
    grass.leaf_density = 0.3;
    let grass_graph = build_plant_graph(&grass);

    let mut tree_organs = tree_a.clone();
    let flower = find_organ("flower.radial").expect("flower definition");
    let mut module = OrganModule::from_def(&flower, "proof-flower");
    module.params.count = 4;
    tree_organs.attach_modules(&[module]);
    let _ = tree_organs.validate();
    let organ_ok = tree_organs.organs.len() > tree_a.organs.len();
    let organ_mesh_added = {
        let mut mesh = MeshData::default();
        let tris = tree_organs.append_organ_meshes(&mut mesh, 0);
        tris > 0
    };

    let stable_tree = tree_a
        .axes
        .iter()
        .map(|axis| axis.id.clone())
        .eq(tree_b.axes.iter().map(|axis| axis.id.clone()))
        && tree_a
            .organs
            .iter()
            .map(|organ| organ.id.clone())
            .eq(tree_b.organs.iter().map(|organ| organ.id.clone()));
    let distinct_engines = tree_a.engine != grass_graph.engine;
    let round_trip = tree_organs
        .to_json()
        .ok()
        .and_then(|json| PlantGraph::from_json(&json).ok())
        .is_some_and(|loaded| loaded == tree_organs);
    let legacy_v0 = serde_json::json!({
        "version": 0,
        "engine": "tree",
        "form": "tree",
        "axes": tree_a.axes,
        "branch_links": tree_a.branch_links,
        "organs": tree_a.organs,
        "traits": tree_a.traits,
    })
    .to_string();
    let migrated_ok = PlantGraph::from_json(&legacy_v0).is_ok();
    let ok = tree_a.validate().is_ok()
        && grass_graph.validate().is_ok()
        && tree_organs.validate().is_ok()
        && stable_tree
        && distinct_engines
        && round_trip
        && migrated_ok
        && organ_ok
        && organ_mesh_added
        && !tree_a.is_structurally_empty()
        && !grass_graph.is_structurally_empty();
    serde_json::json!({
        "ok": ok,
        "version": PLANT_GRAPH_VERSION,
        "tree": tree_a.report_json(),
        "forms": grass_graph.report_json(),
        "stable_ids": stable_tree,
        "distinct_engines": distinct_engines,
        "round_trip": round_trip,
        "legacy_migrated": migrated_ok,
        "extra_organ": organ_ok,
        "extra_organ_geometry": organ_mesh_added,
    })
    .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn graph_smoke_report_is_green() {
        let report: serde_json::Value =
            serde_json::from_str(&plant_graph_smoke_report()).expect("valid report");
        assert_eq!(report["ok"], true, "{report}");
    }
}
