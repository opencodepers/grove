//! The morphology engine interface: the documented contract every Grove plant
//! builder implements behind the plant graph layer.
//!
//! An engine owns one or more plant forms. It turns [`TreeParams`] and a
//! growth amount into a versioned [`PlantGraph`] (topology, organs, surfaces,
//! growth state and traits) and into a render mesh for each level of detail.
//! The builders do not share the generic tree algorithm: each engine grows its
//! own structure from its own rules and seed, and all of them feed the same
//! graph, persistence, preview and export pipeline.
//!
//! See `docs/MORPHOLOGY_ENGINES.md` for the engine list and the steps to add a
//! new engine.

use crate::mesh::TreeMesh;
use crate::model::{PlantForm, TreeParams};
use crate::tree::plant_graph::{GraphEngine, PlantGraph};

/// One registered morphology engine.
#[derive(Clone, Copy)]
pub struct MorphologyEngine {
    /// Envelope id stored on graphs and species descriptors.
    pub engine: GraphEngine,
    /// Stable builder name written into species descriptors.
    pub builder: &'static str,
    /// Plant forms this engine owns.
    pub forms: &'static [PlantForm],
    /// What structure the engine grows, in one sentence.
    pub structure: &'static str,
    /// Library species that best shows the engine.
    pub sample_species: &'static str,
    /// Build the plant graph from the generator settings and a growth amount
    /// (0 sapling to 1 full grown). The graph never reads a render mesh.
    pub build_graph: fn(&TreeParams, f32) -> PlantGraph,
    /// Build up to `count` levels of detail, LOD 0 first.
    pub build_lods: fn(&TreeParams, u32, f32) -> Vec<TreeMesh>,
}

impl MorphologyEngine {
    pub fn id(&self) -> &'static str {
        self.engine.id()
    }

    pub fn label(&self) -> &'static str {
        self.engine.label()
    }

    /// True when this engine owns `form`.
    pub fn supports(&self, form: PlantForm) -> bool {
        self.forms.contains(&form)
    }

    /// Generator settings for the engine's sample species, used by the engine
    /// window and the proof tests. Falls back to neutral settings of the
    /// engine's first form when the library is not available.
    pub fn sample_params(&self) -> TreeParams {
        if let Some(species) = crate::tree::library::build_species(self.sample_species) {
            return species.params();
        }
        let mut params = TreeParams::default();
        params.form = self.forms.first().copied().unwrap_or(PlantForm::Tree);
        params.trunk_height = 1.0;
        params.leaf_density = 0.5;
        params.seed = 4_242;
        params.clamped()
    }

    /// Build the sample plant graph for reports and the engine window.
    pub fn sample_graph(&self) -> PlantGraph {
        (self.build_graph)(&self.sample_params(), 1.0)
    }

    /// Build the sample LOD 0 mesh for reports and the engine window.
    pub fn sample_mesh(&self) -> TreeMesh {
        let params = self.sample_params();
        (self.build_lods)(&params, 1, 1.0)
            .into_iter()
            .next()
            .unwrap_or_else(|| crate::tree::generator::generate_level(&params, 0, 1.0))
    }

    /// One-line description of the engine, its forms and its builder.
    pub fn summary(&self) -> String {
        let forms: Vec<&str> = self.forms.iter().map(|form| form.label()).collect();
        format!(
            "{} · {} · forms: {} · builder {}",
            self.label(),
            self.id(),
            forms.join(", "),
            self.builder
        )
    }

    /// JSON summary for the engine window, reports and proof tests.
    pub fn report_json(&self) -> serde_json::Value {
        let params = self.sample_params();
        let graph = (self.build_graph)(&params, 1.0);
        let mesh = self.sample_mesh();
        let axis_kinds: Vec<String> = {
            let mut kinds: Vec<&str> = graph
                .axes
                .iter()
                .map(|axis| axis.kind.id())
                .collect::<std::collections::BTreeSet<_>>()
                .into_iter()
                .collect();
            kinds.sort();
            kinds.into_iter().map(str::to_owned).collect()
        };
        serde_json::json!({
            "id": self.id(),
            "label": self.label(),
            "builder": self.builder,
            "forms": self.forms.iter().map(|form| form.id()).collect::<Vec<_>>(),
            "structure": self.structure,
            "sample_species": self.sample_species,
            "sample_form": params.form.id(),
            "graph_engine": graph.engine.id(),
            "axes": graph.axes.len(),
            "segments": graph.axes.iter().map(|axis| axis.segments.len()).sum::<usize>(),
            "organ_kinds": graph.organ_counts().into_iter().map(|(kind, count)| serde_json::json!({"kind": kind.id(), "count": count})).collect::<Vec<_>>(),
            "axis_kinds": axis_kinds,
            "traits": graph.traits.len(),
            "triangles": mesh.triangle_count(),
            "bark_triangles": mesh.bark.triangle_count(),
            "leaf_triangles": mesh.leaves.triangle_count(),
            "height_m": mesh.bounds.size().y,
            "valid": graph.validate().is_ok() && mesh.triangle_count() > 20 && !graph.is_structurally_empty(),
        })
    }
}

static TREE_FORMS: &[PlantForm] = &[PlantForm::Tree];
static TUFT_FORMS: &[PlantForm] = &[PlantForm::Grass, PlantForm::Herb];
static ROSETTE_FORMS: &[PlantForm] = &[PlantForm::Rosette];
static FROND_FORMS: &[PlantForm] = &[PlantForm::Fern];
static SUCCULENT_FORMS: &[PlantForm] = &[PlantForm::Succulent];
static VINE_FORMS: &[PlantForm] = &[PlantForm::Climber, PlantForm::Vine];
static RHIZOME_FORMS: &[PlantForm] = &[PlantForm::Rhizome];
static AQUATIC_FORMS: &[PlantForm] = &[PlantForm::Aquatic];
static COLONY_FORMS: &[PlantForm] = &[PlantForm::Colony];
static LEGACY_FORMS: &[PlantForm] = &[
    PlantForm::Bush,
    PlantForm::Palm,
    PlantForm::Shrub,
    PlantForm::Ground,
    PlantForm::Flower,
];

/// Every registered engine, in display order. The legacy forms engine is last
/// and stays for the forms whose existing builders still own their species.
pub fn engines() -> &'static [MorphologyEngine] {
    static ENGINES: [MorphologyEngine; 10] = [
        MorphologyEngine {
            engine: GraphEngine::BranchingTree,
            builder: "branching_tree",
            forms: TREE_FORMS,
            structure: "Recursive woody trunk and branch tubes from a seed; multi-stem shrubs use several trunks with low branching.",
            sample_species: "blackthorn",
            build_graph: crate::tree::generator::plant_graph_for,
            build_lods: crate::tree::generator::generate_lods_grown,
        },
        MorphologyEngine {
            engine: GraphEngine::Tuft,
            builder: "tuft_blades",
            forms: TUFT_FORMS,
            structure: "A sheaf of curved blades from one base: grass ribbons with seed heads, or herb stems with narrow leaves and flower spikes.",
            sample_species: "lavender",
            build_graph: crate::tree::forms::plant_graph_for,
            build_lods: crate::tree::forms::generate_lods,
        },
        MorphologyEngine {
            engine: GraphEngine::Rosette,
            builder: "rosette_rings",
            forms: ROSETTE_FORMS,
            structure: "Whorls of radiating leaf ribbons around a low crown with central flower stalks and composite blooms.",
            sample_species: "dandelion",
            build_graph: crate::tree::forms::plant_graph_for,
            build_lods: crate::tree::forms::generate_lods,
        },
        MorphologyEngine {
            engine: GraphEngine::Frond,
            builder: "frond_rachis",
            forms: FROND_FORMS,
            structure: "Arching rachis tubes with paired leaflets along each side; fronds unroll from a root crown and differ by species.",
            sample_species: "bracken",
            build_graph: crate::tree::forms::plant_graph_for,
            build_lods: crate::tree::forms::generate_lods,
        },
        MorphologyEngine {
            engine: GraphEngine::Succulent,
            builder: "segmented_succulent",
            forms: SUCCULENT_FORMS,
            structure: "Fleshy ribbed bodies in leaf material: segmented cactus columns with arms and spines, or thick toothed leaves in a spiral.",
            sample_species: "saguaro",
            build_graph: crate::tree::forms::plant_graph_for,
            build_lods: crate::tree::forms::generate_lods,
        },
        MorphologyEngine {
            engine: GraphEngine::Vine,
            builder: "twining_vine",
            forms: VINE_FORMS,
            structure: "Twining stems that wind around a support and reach out at the top, or tendril vines with a woody twist and hanging clusters.",
            sample_species: "grape_vine",
            build_graph: crate::tree::forms::plant_graph_for,
            build_lods: crate::tree::forms::generate_lods,
        },
        MorphologyEngine {
            engine: GraphEngine::Rhizome,
            builder: "rhizome_runners",
            forms: RHIZOME_FORMS,
            structure: "A horizontal runner axis near the ground with spaced upright shoots, paired leaves and flower stalks at the nodes.",
            sample_species: "lily_of_the_valley",
            build_graph: crate::tree::forms::plant_graph_for,
            build_lods: crate::tree::forms::generate_lods,
        },
        MorphologyEngine {
            engine: GraphEngine::Aquatic,
            builder: "aquatic_wetland",
            forms: AQUATIC_FORMS,
            structure: "Floating pads on underwater stems with lifted blooms, or emergent wetland stalks with strap leaves and cylindrical heads.",
            sample_species: "water_lily",
            build_graph: crate::tree::forms::plant_graph_for,
            build_lods: crate::tree::forms::generate_lods,
        },
        MorphologyEngine {
            engine: GraphEngine::Colony,
            builder: "moss_lichen_colony",
            forms: COLONY_FORMS,
            structure: "A low cushion covered in many small shoots or crust lobes, with sporophyte stalks for moss or apothecia cups for lichen.",
            sample_species: "moss_cushion",
            build_graph: crate::tree::forms::plant_graph_for,
            build_lods: crate::tree::forms::generate_lods,
        },
        MorphologyEngine {
            engine: GraphEngine::PlantForms,
            builder: "plant_forms",
            forms: LEGACY_FORMS,
            structure: "The original form builders kept for existing species: bush canes, palm crowns, woody shrubs, ground mats and flower stems.",
            sample_species: "hawthorn",
            build_graph: crate::tree::forms::plant_graph_for,
            build_lods: crate::tree::forms::generate_lods,
        },
    ];
    &ENGINES
}

/// The engine that owns a plant form.
pub fn engine_for_form(form: PlantForm) -> &'static MorphologyEngine {
    let engine = GraphEngine::for_form(form);
    engine_by_id(engine.id()).expect("every graph engine is registered")
}

/// Find an engine by its id.
pub fn engine_by_id(id: &str) -> Option<&'static MorphologyEngine> {
    engines().iter().find(|entry| entry.id() == id)
}

/// Build a plant graph with the engine that owns its form.
pub fn build_engine_graph(params: &TreeParams, growth: f32) -> PlantGraph {
    let params = params.clamped();
    let engine = engine_for_form(params.form);
    (engine.build_graph)(&params, growth.clamp(0.0, 1.0))
}

/// Build LODs with the engine that owns the plant form.
pub fn build_engine_lods(params: &TreeParams, count: u32, growth: f32) -> Vec<TreeMesh> {
    let params = params.clamped();
    let engine = engine_for_form(params.form);
    (engine.build_lods)(&params, count, growth.clamp(0.0, 1.0))
}

/// Stable geometry fingerprint for the engine proof tests and reports.
pub fn mesh_fingerprint(mesh: &TreeMesh) -> u64 {
    let mut value = 0xcbf2_9ce4_8422_2325u64;
    for part in [&mesh.bark, &mesh.roots, &mesh.leaves] {
        for position in &part.positions {
            for channel in position {
                value = (value ^ u64::from(channel.to_bits())).wrapping_mul(0x100_0000_01b3);
            }
        }
        for index in &part.indices {
            value = (value ^ u64::from(*index)).wrapping_mul(0x100_0000_01b3);
        }
    }
    value
}

/// Smoke report for the browser and CLI: every engine builds its sample,
/// produces a valid graph and real geometry, gives the same output twice for
/// the same seed, changes with the seed and with variation, and round-trips
/// through graph JSON. Returns JSON.
pub fn morphology_smoke_report() -> String {
    use crate::species::{SeedMode, Variation};
    let mut engines_report = Vec::new();
    let mut fingerprints = std::collections::BTreeSet::new();
    let mut ok = true;
    for engine in engines() {
        let params = engine.sample_params();
        let graph = (engine.build_graph)(&params, 1.0);
        let mesh = engine.sample_mesh();
        let mesh_again = engine.sample_mesh();
        let fingerprint = mesh_fingerprint(&mesh);
        let stable_seed = fingerprint == mesh_fingerprint(&mesh_again);
        let mut other_seed = params.clone();
        other_seed.seed = params.seed.wrapping_add(9_973);
        let seed_changes = mesh_fingerprint(&engine.sample_mesh_for(&other_seed)) != fingerprint;
        let variation = Variation::small();
        let varied_a = variation.apply_individual(&params, SeedMode::Random, 3);
        let varied_b = variation.apply_individual(&params, SeedMode::Random, 3);
        let variation_changes = mesh_fingerprint(&engine.sample_mesh_for(&varied_a)) != fingerprint;
        let variation_stable = mesh_fingerprint(&engine.sample_mesh_for(&varied_a))
            == mesh_fingerprint(&engine.sample_mesh_for(&varied_b));
        let graph_round_trip = graph
            .to_json()
            .ok()
            .and_then(|json| PlantGraph::from_json(&json).ok())
            .is_some_and(|back| back == graph);
        let valid = graph.validate().is_ok()
            && graph.engine == engine.engine
            && mesh.triangle_count() > 20
            && !graph.is_structurally_empty()
            && graph.axes.iter().any(|axis| {
                matches!(
                    axis.kind,
                    crate::tree::plant_graph::AxisKind::Trunk
                        | crate::tree::plant_graph::AxisKind::Stem
                        | crate::tree::plant_graph::AxisKind::Frond
                        | crate::tree::plant_graph::AxisKind::Runner
                        | crate::tree::plant_graph::AxisKind::Branch
                )
            });
        let entry_ok = valid
            && stable_seed
            && seed_changes
            && variation_changes
            && variation_stable
            && graph_round_trip;
        if !entry_ok {
            ok = false;
        }
        fingerprints.insert(fingerprint);
        engines_report.push(serde_json::json!({
            "id": engine.id(),
            "builder": engine.builder,
            "forms": engine.forms.iter().map(|form| form.id()).collect::<Vec<_>>(),
            "sample_species": engine.sample_species,
            "graph_engine": graph.engine.id(),
            "axes": graph.axes.len(),
            "segments": graph.axes.iter().map(|axis| axis.segments.len()).sum::<usize>(),
            "organs": graph.organs.len(),
            "triangles": mesh.triangle_count(),
            "height_m": mesh.bounds.size().y,
            "ok": entry_ok,
            "valid": valid,
            "stable_seed": stable_seed,
            "seed_changes": seed_changes,
            "variation_changes": variation_changes,
            "variation_stable": variation_stable,
            "graph_round_trip": graph_round_trip,
        }));
    }
    serde_json::json!({
        "ok": ok && fingerprints.len() == engines().len(),
        "engines": engines().len(),
        "distinct_shapes": fingerprints.len(),
        "forms_covered": PlantForm::ALL.iter().filter(|form| engine_by_id(GraphEngine::for_form(**form).id()).is_some_and(|engine| engine.supports(**form))).count(),
        "entries": engines_report,
    })
    .to_string()
}

impl MorphologyEngine {
    /// Build LOD 0 for explicit parameters (used by the smoke report).
    pub fn sample_mesh_for(&self, params: &TreeParams) -> TreeMesh {
        (self.build_lods)(params, 1, 1.0)
            .into_iter()
            .next()
            .unwrap_or_default()
    }
}
