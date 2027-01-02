//! Unified plant-authoring project: one plant on one species on one ecosystem.
//!
//! Species Studio, Plant Designer, Procedural Graph, Custom Organ Builder and
//! Ecosystem Designer all edit the same [`SpeciesFile`] held by this project.
//! High-level parameters change the generator, low-level edits change organ
//! modules and the plant graph, and ecosystem instances keep a live link to
//! the species they were generated from. The same code runs in the desktop
//! window, the browser build and the tests.

use serde::{Deserialize, Serialize};

use crate::model::{Materials, TreeParams};
use crate::species::SpeciesFile;

/// One placed plant in the authoring ecosystem. It points at the species id
/// it was generated from, so an edit to the species updates every linked
/// instance.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AuthoringInstance {
    /// Stable instance number, starting at 1.
    pub id: u32,
    /// Id of the species this instance was generated from.
    pub species_id: String,
    /// Display name shown in the ecosystem list.
    pub label: String,
    /// Ground position east of the origin, in metres.
    pub x: f32,
    /// Ground position south of the origin, in metres.
    pub z: f32,
    /// Planted age in years.
    pub age: f32,
    /// Per-instance size scale on top of the species height.
    pub scale: f32,
}

/// A high-level parameter of the authoring plant. Every one maps to a
/// generator field that both the branching tree and the form engines read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AuthoringParam {
    Height,
    LeafSize,
    LeafDensity,
    Spread,
}

impl AuthoringParam {
    pub const ALL: [Self; 4] = [
        Self::Height,
        Self::LeafSize,
        Self::LeafDensity,
        Self::Spread,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Height => "Plant height",
            Self::LeafSize => "Leaf size",
            Self::LeafDensity => "Leaf density",
            Self::Spread => "Spread",
        }
    }

    pub fn unit(self) -> &'static str {
        match self {
            Self::Height => "m",
            _ => "",
        }
    }

    /// Slider range for the authoring window.
    pub fn range(self) -> std::ops::RangeInclusive<f32> {
        match self {
            Self::Height => 1.0..=12.0,
            Self::LeafSize => 0.05..=2.0,
            Self::LeafDensity => 0.0..=1.0,
            Self::Spread => 0.0..=1.0,
        }
    }

    pub fn value(self, params: &TreeParams) -> f32 {
        match self {
            Self::Height => params.trunk_height,
            Self::LeafSize => params.leaf_size,
            Self::LeafDensity => params.leaf_density,
            Self::Spread => params.spread,
        }
    }

    pub fn set(self, params: &mut TreeParams, value: f32) {
        let value = value.clamp(*self.range().start(), *self.range().end());
        match self {
            Self::Height => params.trunk_height = value.max(1.0),
            Self::LeafSize => params.leaf_size = value,
            Self::LeafDensity => params.leaf_density = value,
            Self::Spread => params.spread = value,
        }
    }
}

/// The names of the five connected authoring workspaces, in workflow order.
pub const WORKSPACES: [&str; 5] = [
    "Species Studio",
    "Plant Designer",
    "Procedural Graph",
    "Custom Organ Builder",
    "Ecosystem Designer",
];

/// One authored project: a species, its plant graph, its ecosystem instances
/// and the history of workflow steps done on it.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AuthoringProject {
    /// Project name.
    pub name: String,
    /// The planted species, the single source of truth for geometry, organs,
    /// materials and the plant graph.
    pub species: SpeciesFile,
    /// Ecosystem instances generated from this species.
    pub instances: Vec<AuthoringInstance>,
    /// Workflow steps in the order they were done.
    pub history: Vec<String>,
}

impl AuthoringProject {
    /// Start a project from a species. The species keeps its id, name and
    /// morphology exactly as the library or a saved file gave it.
    pub fn new(name: impl Into<String>, mut species: SpeciesFile) -> Self {
        if species.plant_graph.is_none() {
            let _ = species.ensure_plant_graph();
        }
        Self {
            name: name.into(),
            species,
            instances: Vec::new(),
            history: Vec::new(),
        }
    }

    /// Start a project from the live plant parameters and materials.
    pub fn from_live_plant(
        name: impl Into<String>,
        params: &TreeParams,
        materials: &Materials,
    ) -> Result<Self, String> {
        let name = name.into();
        let mut species = SpeciesFile::from_plant(name.clone(), params, materials);
        species.plant_graph = None;
        species.ensure_plant_graph()?;
        species.validate()?;
        Ok(Self::new(name, species))
    }

    /// Species id every instance links to.
    pub fn species_id(&self) -> &str {
        &self.species.id
    }

    /// Morphology engine id of the project species.
    pub fn engine_id(&self) -> &str {
        &self.species.morphology.engine
    }

    /// Number of ecosystem instances generated from the project species.
    pub fn linked_instances(&self) -> usize {
        self.instances
            .iter()
            .filter(|instance| instance.species_id == self.species.id)
            .count()
    }

    /// True when the species and its plant graph are valid.
    pub fn validate(&self) -> Result<(), String> {
        self.species.validate()?;
        if let Some(graph) = &self.species.plant_graph {
            graph.validate()?;
        } else {
            return Err("The project species has no plant graph.".to_owned());
        }
        for instance in &self.instances {
            if instance.species_id != self.species.id {
                return Err(format!(
                    "Instance {} points at species \"{}\", not \"{}\".",
                    instance.id, instance.species_id, self.species.id
                ));
            }
        }
        Ok(())
    }

    /// Record one workflow step.
    pub fn record(&mut self, step: impl Into<String>) {
        self.history.push(step.into());
    }

    /// Set one high-level parameter on the species generator and rebuild the
    /// plant graph. Returns the clamped value.
    pub fn set_param(&mut self, param: AuthoringParam, value: f32) -> Result<f32, String> {
        let mut generator = self.species.generator.clone().clamped();
        param.set(&mut generator, value);
        generator.form = self.species.form;
        generator.seed = self.species.seed.value;
        self.species.generator = generator.clamped();
        self.species.generator.form = self.species.form;
        self.rebuild_graph()?;
        Ok(param.value(&self.species.generator))
    }

    /// Keep descriptor mirrors, organ modules and the plant graph in step with
    /// the generator.
    pub fn rebuild_graph(&mut self) -> Result<(), String> {
        self.species.generator.form = self.species.form;
        self.species.generator.organs = self.species.organs.clone();
        self.species.sync_descriptor();
        self.species.organs = self.species.generator.organs.clone();
        self.species.plant_graph = None;
        self.species.ensure_plant_graph()?;
        self.species.validate()?;
        Ok(())
    }

    /// Attach one organ definition from the organ library to the species.
    /// Returns the new module id.
    pub fn add_organ(&mut self, organ_id: &str) -> Result<String, String> {
        let def = crate::tree::organs::find_organ(organ_id)
            .ok_or_else(|| format!("Unknown organ definition \"{organ_id}\"."))?;
        let mut index = 1usize;
        let id = loop {
            let candidate = format!("organ-{index}");
            if !self
                .species
                .generator
                .organs
                .iter()
                .any(|module| module.id == candidate)
            {
                break candidate;
            }
            index += 1;
        };
        let mut module = crate::tree::organs::OrganModule::from_def(&def, id.clone());
        module.params.seed =
            self.species.generator.seed ^ (self.species.generator.organs.len() as u64 + 1) ^ 0x0A11;
        self.species.generator.organs.push(module);
        self.species.organs = self.species.generator.organs.clone();
        self.rebuild_graph()?;
        self.record(format!("Added organ {}", def.name));
        Ok(id)
    }

    /// Remove one attached organ module by its stable id.
    pub fn remove_organ(&mut self, module_id: &str) -> Result<bool, String> {
        let before = self.species.generator.organs.len();
        self.species
            .generator
            .organs
            .retain(|module| module.id != module_id);
        if self.species.generator.organs.len() == before {
            return Ok(false);
        }
        self.species.organs = self.species.generator.organs.clone();
        self.rebuild_graph()?;
        self.record(format!("Removed organ module {module_id}"));
        Ok(true)
    }

    /// Compatibility issues for the species traits and organs on this
    /// project's engine (empty when the combination is valid).
    pub fn trait_compatibility_issues(&self) -> Vec<crate::tree::traits::CompatibilityIssue> {
        crate::tree::traits::compatibility_issues(
            self.engine_id(),
            &self.species.effective_traits(),
            &self.species.organs,
        )
    }

    /// Trait presets that are compatible with the project's engine.
    pub fn trait_presets(&self) -> Vec<crate::tree::traits::TraitPreset> {
        crate::tree::traits::presets_for_engine(self.engine_id())
    }

    /// Apply one reusable trait preset to the project species. Incompatible
    /// presets are rejected with the compatibility message unless the project
    /// species has the advanced override on.
    pub fn apply_trait_preset(&mut self, preset_id: &str) -> Result<(), String> {
        let preset = crate::tree::traits::preset(preset_id)
            .ok_or_else(|| format!("Unknown trait preset \"{preset_id}\"."))?;
        self.set_traits(preset.traits)?;
        self.record(format!("Applied trait preset {preset_id}"));
        Ok(())
    }

    /// Replace the project species traits. Rejects incompatible combinations
    /// unless the advanced override is on, and keeps the old traits on error.
    pub fn set_traits(&mut self, traits: crate::tree::traits::SpeciesTraits) -> Result<(), String> {
        let previous = self.species.traits.clone();
        if let Err(error) = self.species.set_traits(traits) {
            self.species.traits = previous;
            return Err(error);
        }
        if let Err(error) = self.rebuild_graph() {
            self.species.traits = previous;
            let _ = self.rebuild_graph();
            return Err(error);
        }
        self.record("Edited species traits".to_owned());
        Ok(())
    }

    /// Turn the advanced compatibility override on or off. Turning it off is
    /// rejected while an incompatible combination is still present.
    pub fn set_advanced_override(&mut self, allow: bool) -> Result<(), String> {
        self.species.set_advanced_override(allow)?;
        self.record(format!(
            "Advanced override {}",
            if allow { "on" } else { "off" }
        ));
        Ok(())
    }

    /// Save the species: validate it, write it to JSON and read it back from
    /// JSON, so the project only keeps a species that survives a file round
    /// trip. Returns the saved species.
    pub fn save_species(&mut self) -> Result<SpeciesFile, String> {
        self.rebuild_graph()?;
        let json = self.species.to_json()?;
        let mut saved = SpeciesFile::from_json(&json)?;
        saved.validate()?;
        saved.ensure_plant_graph()?;
        self.species = saved.clone();
        self.record(format!("Saved species {}", self.species.id));
        Ok(saved)
    }

    /// Place one instance generated from the project species.
    pub fn place(&mut self, x: f32, z: f32, age: f32) -> AuthoringInstance {
        let id = self
            .instances
            .iter()
            .map(|instance| instance.id)
            .max()
            .unwrap_or(0)
            + 1;
        let instance = AuthoringInstance {
            id,
            species_id: self.species.id.clone(),
            label: format!("{} {}", self.species.name, id),
            x,
            z,
            age: age.clamp(0.0, 4000.0),
            scale: 1.0,
        };
        self.instances.push(instance.clone());
        self.record(format!("Placed instance {} at ({:.1}, {:.1})", id, x, z));
        instance
    }

    /// Remove one ecosystem instance by id.
    pub fn remove_instance(&mut self, id: u32) -> bool {
        let before = self.instances.len();
        self.instances.retain(|instance| instance.id != id);
        self.instances.len() != before
    }

    /// Edit the placed species through one of its ecosystem instances: a new
    /// height changes the species for every linked instance, a new scale
    /// changes only that instance. This is the "edit it there" step of the
    /// workflow; the instance controls which plant the user is working on.
    pub fn edit_instance(
        &mut self,
        instance_id: u32,
        height: Option<f32>,
        scale: Option<f32>,
    ) -> Result<(), String> {
        if !self
            .instances
            .iter()
            .any(|instance| instance.id == instance_id)
        {
            return Err(format!("No ecosystem instance with id {instance_id}."));
        }
        if let Some(height) = height {
            let mut generator = self.species.generator.clone().clamped();
            AuthoringParam::Height.set(&mut generator, height);
            self.species.generator = generator.clamped();
            self.species.generator.form = self.species.form;
            self.rebuild_graph()?;
        }
        if let Some(scale) = scale
            && let Some(instance) = self
                .instances
                .iter_mut()
                .find(|instance| instance.id == instance_id)
        {
            instance.scale = scale.clamp(0.4, 2.5);
        }
        self.record(format!("Edited instance {instance_id} in the ecosystem"));
        Ok(())
    }

    /// Effective height of one instance: species height times instance scale.
    pub fn instance_height(&self, instance: &AuthoringInstance) -> f32 {
        self.species.generator.trunk_height * instance.scale
    }

    /// Fingerprint of the current plant graph JSON, so callers can prove a
    /// low-level edit changed the graph and the mesh built from it.
    pub fn graph_fingerprint(&self) -> u64 {
        let Some(json) = self
            .species
            .plant_graph
            .as_ref()
            .and_then(|g| g.to_json().ok())
        else {
            return 0;
        };
        let mut hash = 0xcbf2_9ce4_8422_2325u64;
        for byte in json.bytes() {
            hash = (hash ^ u64::from(byte)).wrapping_mul(0x100_0000_01b3);
        }
        hash
    }

    /// Build the LOD0 mesh of the project species.
    pub fn build_mesh(&self) -> crate::mesh::TreeMesh {
        let params = self.species.individual_params(0);
        crate::generator::generate_level(&params, 0, 1.0)
    }

    /// Export the project species as a binary glTF (GLB), with the same
    /// in-memory writer the desktop and browser exporters use.
    pub fn export_glb(&self) -> Result<Vec<u8>, String> {
        let mesh = self.build_mesh();
        crate::export::gltf::build_gltf_scene_with_animations_and_age(
            &mesh,
            None,
            &self.species.materials,
            None,
            "LOD0",
            &crate::model::Wind::default(),
            &crate::export::wind_bake::WindBake::default(),
            0,
            &crate::export::growth_bake::GrowthBake::default(),
            &crate::export::growth_bake::GrowthAge::default(),
        )
        .and_then(|(document, bin)| crate::export::gltf::to_glb(&document, &bin))
    }

    /// Export the project species as Wavefront OBJ text.
    pub fn export_obj(&self) -> Result<String, String> {
        let mesh = self.build_mesh();
        Ok(crate::export::obj::obj_text_scene_with_snow(
            &mesh,
            None,
            "leaves.mtl",
            self.species.materials.snow,
        ))
    }

    /// Ecosystem file: the species link, every instance and the counts the
    /// ecosystem generator uses. Deterministic for a given project.
    pub fn export_ecosystem_json(&self) -> Result<String, String> {
        let mesh = self.build_mesh();
        let instances: Vec<serde_json::Value> = self
            .instances
            .iter()
            .map(|instance| {
                serde_json::json!({
                    "id": instance.id,
                    "label": instance.label,
                    "species_id": instance.species_id,
                    "x": instance.x,
                    "z": instance.z,
                    "age": instance.age,
                    "scale": instance.scale,
                    "height_m": self.instance_height(instance),
                })
            })
            .collect();
        let value = serde_json::json!({
            "format": "grove.authoring.ecosystem",
            "version": 1,
            "project": self.name,
            "species": {
                "id": self.species.id,
                "name": self.species.name,
                "engine": self.species.morphology.engine,
                "builder": self.species.morphology.builder,
                "organs": self.species.organs.len(),
                "triangles": mesh.triangle_count(),
                "height_m": self.species.generator.trunk_height,
            },
            "linked_instances": self.linked_instances(),
            "instances": instances,
            "history": self.history,
        });
        let mut text = serde_json::to_string_pretty(&value)
            .map_err(|error| format!("Cannot write ecosystem JSON: {error}"))?;
        text.push('\n');
        Ok(text)
    }

    /// Save the whole project as JSON text.
    pub fn to_json(&self) -> Result<String, String> {
        let mut text = serde_json::to_string_pretty(self)
            .map_err(|error| format!("Cannot write authoring project: {error}"))?;
        text.push('\n');
        Ok(text)
    }

    /// Read a project back from JSON text.
    pub fn from_json(text: &str) -> Result<Self, String> {
        let project: Self = serde_json::from_str(text)
            .map_err(|error| format!("Cannot read authoring project: {error}"))?;
        project.validate()?;
        Ok(project)
    }
}

/// Run the whole authoring workflow with no window and no files, the same
/// code the desktop window and the browser review URL run:
/// author a plant, save it as a species, place it in an ecosystem, edit it
/// there through an instance, and export the plant and the ecosystem.
pub fn authoring_smoke_report() -> String {
    let mut failed: Vec<String> = Vec::new();
    let mut steps: Vec<&str> = Vec::new();

    // 1. Author: start from a non-tree engine species and edit it with both
    //    high-level parameters and a low-level organ module.
    let base = match crate::tree::library::build_species("lavender") {
        Some(species) => species,
        None => {
            return serde_json::json!({
                "ok": false,
                "failed": ["lavender is missing from the species library"],
            })
            .to_string();
        }
    };
    let engine = base.morphology.engine.clone();
    let mut project = AuthoringProject::new("Studio lavender", base);
    let axes_before = project.species.organs.len();
    let graph_before = project.graph_fingerprint();
    let height_before = project.species.generator.trunk_height;
    let density = match project.set_param(AuthoringParam::LeafDensity, 0.62) {
        Ok(value) => value,
        Err(error) => {
            failed.push(format!("high-level edit: {error}"));
            0.0
        }
    };
    let added = match project.add_organ("flower.radial") {
        Ok(id) => {
            if let Some(module) = project
                .species
                .generator
                .organs
                .iter_mut()
                .find(|module| module.id == id)
            {
                module.params.count = module.params.count.clamp(2, 6);
                module.params.size = (module.params.size * 1.15).min(0.6);
            }
            if let Err(error) = project.rebuild_graph() {
                failed.push(format!("organ rebuild: {error}"));
            }
            true
        }
        Err(error) => {
            failed.push(format!("organ edit: {error}"));
            false
        }
    };
    let authored = (density - 0.62).abs() < 1e-4
        && added
        && project.species.organs.len() > axes_before
        && project.graph_fingerprint() != graph_before
        && (project.species.generator.trunk_height - height_before).abs() < 1e-4;
    if authored {
        steps.push("Author");
        project.record("Authored lavender with high-level parameters and a new organ");
    } else {
        failed.push("author step did not change the plant as expected".to_owned());
    }
    let triangles_after_author = project.build_mesh().triangle_count();

    // 2. Save: validate, write JSON, read it back and keep the reopened copy.
    let saved_id = project.species.id.clone();
    let mut saved_round_trip = false;
    match project.save_species() {
        Ok(saved) => {
            let round_trip = saved
                .to_json()
                .ok()
                .and_then(|json| SpeciesFile::from_json(&json).ok());
            saved_round_trip = round_trip.is_some()
                && saved.id == saved_id
                && saved.plant_graph.is_some()
                && saved.validate().is_ok();
            if saved_round_trip {
                steps.push("Save species");
            } else {
                failed.push("saved species did not survive the JSON round trip".to_owned());
            }
        }
        Err(error) => failed.push(format!("save species: {error}")),
    }
    let graph_after_save = project.graph_fingerprint();

    // 3. Place: three linked instances in the ecosystem.
    let spots = [(0.0f32, 0.0f32, 4.0f32), (1.6, -0.4, 5.5), (-1.1, 1.0, 3.0)];
    for (x, z, age) in spots {
        project.place(x, z, age);
    }
    let linked_before = project.linked_instances();
    let placed = project.instances.len() == 3
        && linked_before == 3
        && project
            .instances
            .iter()
            .all(|instance| instance.species_id == saved_id);
    if placed {
        steps.push("Place in ecosystem");
    } else {
        failed.push("ecosystem placement did not link three instances".to_owned());
    }

    // 4. Edit in the ecosystem through instance 2: new species height and a
    //    per-instance scale. Every linked instance follows the new height.
    let instance_id = project
        .instances
        .get(1)
        .map(|instance| instance.id)
        .unwrap_or(0);
    let edited_height = 1.45f32;
    let edit = project.edit_instance(instance_id, Some(edited_height), Some(1.1));
    let graph_after_edit = project.graph_fingerprint();
    let species_height = project.species.generator.trunk_height;
    let instance_heights: Vec<f32> = project
        .instances
        .iter()
        .map(|instance| (project.instance_height(instance) * 1000.0).round() / 1000.0)
        .collect();
    let edited = edit.is_ok()
        && (species_height - edited_height).abs() < 1e-3
        && graph_after_edit != graph_after_save
        && project.linked_instances() == 3
        && instance_heights.iter().all(|height| {
            (height - species_height * 1.1).abs() < 0.01 || (height - species_height).abs() < 0.01
        });
    if edited {
        steps.push("Edit in ecosystem");
    } else {
        failed.push("ecosystem edit did not update the species and its instances".to_owned());
    }

    // 5. Export: GLB, OBJ, ecosystem JSON, and the project file round trip.
    let glb_bytes = match project.export_glb() {
        Ok(bytes) if bytes.len() > 2000 && bytes.starts_with(b"glTF") => bytes.len(),
        Ok(bytes) => {
            failed.push(format!("GLB export was only {} bytes", bytes.len()));
            bytes.len()
        }
        Err(error) => {
            failed.push(format!("GLB export: {error}"));
            0
        }
    };
    let obj_lines = match project.export_obj() {
        Ok(text)
            if text.lines().any(|line| line.starts_with("v "))
                && text.lines().any(|line| line.starts_with("f ")) =>
        {
            text.lines().count()
        }
        Ok(_) => {
            failed.push("OBJ export has no vertices or faces".to_owned());
            0
        }
        Err(error) => {
            failed.push(format!("OBJ export: {error}"));
            0
        }
    };
    let ecosystem_json = project.export_ecosystem_json().unwrap_or_default();
    let ecosystem_ok = serde_json::from_str::<serde_json::Value>(&ecosystem_json)
        .map(|value| {
            value["linked_instances"].as_u64() == Some(3)
                && value["species"]["id"].as_str() == Some(saved_id.as_str())
                && value["instances"].as_array().map(|list| list.len()) == Some(3)
        })
        .unwrap_or(false);
    if !ecosystem_ok {
        failed.push("ecosystem JSON does not list the linked instances".to_owned());
    }
    let project_round_trip = project
        .to_json()
        .ok()
        .and_then(|text| AuthoringProject::from_json(&text).ok())
        .map(|copy| copy.instances == project.instances && copy.species.id == saved_id)
        .unwrap_or(false);
    if !project_round_trip {
        failed.push("authoring project did not survive its own JSON round trip".to_owned());
    }
    let exported = glb_bytes > 2000 && obj_lines > 0 && ecosystem_ok && project_round_trip;
    if exported {
        steps.push("Export");
    }

    let ok = failed.is_empty() && steps.len() == 5;
    serde_json::json!({
        "ok": ok,
        "workspaces": WORKSPACES.len(),
        "steps": steps,
        "species": project.species.name,
        "species_id": saved_id,
        "engine": engine,
        "organs": project.species.organs.len(),
        "triangles": triangles_after_author,
        "leaf_density": density,
        "saved_round_trip": saved_round_trip,
        "instances": project.instances.len(),
        "linked_instances": project.linked_instances(),
        "edited_height_m": species_height,
        "instance_heights_m": instance_heights,
        "graph_changed": graph_after_edit != graph_after_save,
        "glb_bytes": glb_bytes,
        "obj_lines": obj_lines,
        "ecosystem_bytes": ecosystem_json.len(),
        "project_round_trip": project_round_trip,
        "failed": failed,
    })
    .to_string()
}
