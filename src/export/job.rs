//! Background export runs, so the window keeps drawing while files are written.
//!
//! One worker thread runs the rows in order and sends a line for each step. The
//! app drains those lines into the Output log every frame, so a slow export
//! never blocks a frame and a failed row does not stop the next one.

use crate::billboard::Billboard;
use crate::export;
use crate::mesh::TreeMesh;
use crate::model::{Materials, Wind};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, channel};

/// One export the Output panel can run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportKind {
    Obj,
    Gltf,
    Lods,
    Billboard,
    WindSamples,
    Collision,
}

impl ExportKind {
    pub const ALL: [ExportKind; 6] = [
        ExportKind::Obj,
        ExportKind::Gltf,
        ExportKind::Lods,
        ExportKind::Billboard,
        ExportKind::WindSamples,
        ExportKind::Collision,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ExportKind::Obj => "OBJ",
            ExportKind::Gltf => "glTF",
            ExportKind::Lods => "LOD set",
            ExportKind::Billboard => "Billboard",
            ExportKind::WindSamples => "Wind samples",
            ExportKind::Collision => "Collision",
        }
    }

    pub fn format(self) -> &'static str {
        match self {
            ExportKind::Obj => ".obj + .mtl",
            ExportKind::Gltf => ".glb",
            ExportKind::Lods => ".glb per level",
            ExportKind::Billboard => ".glb sheet",
            ExportKind::WindSamples => ".json",
            ExportKind::Collision => ".glb boxes",
        }
    }

    pub fn pattern(self) -> &'static str {
        match self {
            ExportKind::Obj => "<name>.obj",
            ExportKind::Gltf => "<name>.glb",
            ExportKind::Lods => "<name>_LOD0.glb …",
            ExportKind::Billboard => "<name>_billboard.glb",
            ExportKind::WindSamples => "wind_samples.json",
            ExportKind::Collision => "<name>_collision.glb",
        }
    }
}

/// What the worker needs. Everything is cloned, so the app keeps drawing.
pub struct ExportInput {
    pub folder: PathBuf,
    pub name: String,
    pub tree: TreeMesh,
    pub lods: Vec<TreeMesh>,
    pub billboard: Option<Billboard>,
    pub materials: Materials,
    pub wind: Wind,
    /// The glTF wind bake settings. Off writes the static glTF as before.
    pub wind_bake: crate::export::wind_bake::WindBake,
    /// The glTF growth bake settings. Off writes no growth clip.
    pub growth_bake: crate::export::growth_bake::GrowthBake,
    /// The age curve the growth clip follows: lifespan, rate and end age.
    pub growth_age: crate::export::growth_bake::GrowthAge,
    pub cast_shadow: bool,
    pub billboard_planes: u32,
    /// Billboard export settings: 1, 4 or 8 views and the total atlas height.
    pub billboard_views: u32,
    pub billboard_atlas_size: u32,
    /// The growth the forest is built at.
    pub growth: f32,
    /// The forest values when the scene is in Forest mode. The OBJ and glTF
    /// rows then write `forest.obj` and `forest.glb`, one node per tree.
    pub forest: Option<crate::tree::forest::ForestParams>,
    /// The level every tree of a forest export is written at, 0 to 2.
    pub forest_lod: u32,
    /// True writes one tree mesh and instances it in the file; false writes
    /// every tree's own mesh.
    pub forest_shared: bool,
    /// Species variation applied per tree in Forest mode.
    pub forest_variation: crate::tree::forest::ForestVariation,
    pub params: crate::model::TreeParams,
    /// Ground props of the single-tree scene: grass tufts, rocks and stones.
    /// The OBJ and glTF rows write them beside the tree.
    pub ground_props: crate::tree::props::GroundProps,
}

/// A running export: the lines it has sent, and whether it is still working.
pub struct ExportJob {
    pub rx: Receiver<(bool, String)>,
    pub running: Arc<AtomicBool>,
}

/// Start the rows on a worker thread. The lines arrive through the receiver.
pub fn start(input: ExportInput, kinds: Vec<ExportKind>) -> ExportJob {
    let (tx, rx) = channel();
    let running = Arc::new(AtomicBool::new(true));
    let flag = running.clone();
    std::thread::spawn(move || {
        for kind in kinds {
            let what = if let Some(forest) = &input.forest {
                if matches!(kind, ExportKind::Obj | ExportKind::Gltf) {
                    let report = crate::tree::forest_report::report_at_with_variation(
                        &input.params,
                        forest,
                        &input.forest_variation,
                        input.growth,
                        input.forest_lod as usize,
                    );
                    report.line()
                } else {
                    format!("{} triangles", input.tree.triangle_count())
                }
            } else {
                format!("{} triangles", input.tree.triangle_count())
            };
            let _ = tx.send((false, format!("{}: writing {}â€¦", kind.label(), what)));
            match run(kind, &input) {
                Ok(note) => {
                    let _ = tx.send((false, format!("{}: done, {note}", kind.label())));
                }
                Err(error) => {
                    let _ = tx.send((true, format!("{}: failed, {error}", kind.label())));
                }
            }
        }
        flag.store(false, Ordering::SeqCst);
    });
    ExportJob { rx, running }
}

/// Reasons a requested wind or growth bake cannot run on this export row.
/// The desktop job and the browser export log both list them the same way
/// shader drops are listed, so a dropped bake is never silent. The glTF row
/// is the only row that writes animation clips; a forest glTF carries the
/// growth clip only.
pub fn bake_drop_lines(kind: ExportKind, input: &ExportInput) -> Vec<String> {
    let mut lines = Vec::new();
    if input.wind_bake.enabled {
        if kind != ExportKind::Gltf {
            lines.push(format!(
                "  drop wind bake: {} does not carry the glTF wind clip; only the glTF row writes it",
                kind.label()
            ));
        } else if input.forest.is_some() {
            lines.push(
                "  drop wind bake: the forest glTF carries the growth clip only; wind bake works on the single tree glTF row"
                    .to_owned(),
            );
        }
    }
    if input.growth_bake.enabled && kind != ExportKind::Gltf {
        lines.push(format!(
            "  drop growth bake: {} does not carry the glTF growth clip; only the glTF row writes it",
            kind.label()
        ));
    }
    lines
}

/// Run one export row, then add the node shader export report and any dropped
/// bake reasons. Every node or bake the row cannot carry is listed in the
/// Output log, never silent.
fn run(kind: ExportKind, input: &ExportInput) -> Result<String, String> {
    let note = run_kind(kind, input)?;
    let mut lines = input.materials.shader_report_lines();
    lines.extend(bake_drop_lines(kind, input));
    if lines.is_empty() {
        Ok(note)
    } else {
        Ok(format!("{note}\n{}", lines.join("\n")))
    }
}

fn run_kind(kind: ExportKind, input: &ExportInput) -> Result<String, String> {
    // In Forest mode the app hands over the base materials, because the
    // species builder applies the season to each species. Single-tree rows
    // read the season materials here so a billboard or OBJ from Forest mode
    // still shows the forest season.
    let single_materials = match &input.forest {
        Some(forest) => crate::tree::season::seasonal_materials(
            &input.materials,
            forest.season,
            forest.season_amount,
        ),
        None => input.materials.clone(),
    };
    let mut baked_tree = input.tree.clone();
    crate::tree::generator::bake_tree(&mut baked_tree, &single_materials);
    let mut baked_lods = input.lods.clone();
    crate::tree::generator::apply_bakes(&mut baked_lods, &single_materials);
    std::fs::create_dir_all(&input.folder)
        .map_err(|error| format!("cannot make the folder {}: {error}", input.folder.display()))?;
    let shadow = if input.cast_shadow {
        ", shadow on (a ground blob, not a shadow map)"
    } else {
        ", shadow off"
    };
    match kind {
        ExportKind::Obj => {
            if let Some(forest) = &input.forest {
                // Forest mode: one object per tree, in one file.
                let trees =
                    crate::tree::forest::ForestScene::build_export_at_with_variation_and_materials(
                        &input.params,
                        &input.materials,
                        forest,
                        &input.forest_variation,
                        input.growth,
                        input.forest_lod as usize,
                    );
                let path = input.folder.join("forest.obj");
                export::export_forest_obj(&path, &trees.trees, &input.materials)?;
                let json_path = input.folder.join("forest.json");
                export::export_forest_json_with(&json_path, forest, &trees.trees)?;
                return Ok(format!(
                    "{}, {} trees at LOD{}, {} (and forest.json)",
                    path.display(),
                    trees.len(),
                    input.forest_lod,
                    size_note(&path)
                ));
            }
            let path = input.folder.join(format!("{}.obj", input.name));
            let props =
                crate::tree::props::scene_props(&input.ground_props, &input.params, &baked_tree);
            export::export_obj_scene(&path, &baked_tree, props.as_ref(), &single_materials)?;
            Ok(format!("{}, {}{shadow}", path.display(), size_note(&path)))
        }
        ExportKind::Gltf => {
            if let Some(forest) = &input.forest {
                // The wind bake is dropped for forests with a reason line from
                // `bake_drop_lines`; the growth bake is written by the forest
                // exporter.
                // A streaming forest exports tile by tile: only one tile's
                // meshes are alive at once, and forest.json streams the same
                // tile order.
                if forest.streaming.on
                    && !input.growth_bake.enabled
                    && !input.forest_shared
                    && input.forest_lod == 0
                {
                    let path = input.folder.join("forest.glb");
                    let report = export::export_forest_glb_streaming(
                        &path,
                        &input.params,
                        &input.materials,
                        forest,
                    )?;
                    let json_path = input.folder.join("forest.json");
                    let (json_bytes, _) = export::export_forest_json_streaming_with(
                        &json_path,
                        &input.params,
                        &input.materials,
                        forest,
                    )?;
                    return Ok(format!(
                        "{}, {} trees in {} stream tiles ({} at peak), {} nodes, {:.1} MB, forest.json {} bytes",
                        path.display(),
                        report.trees,
                        report.tiles,
                        report.peak_trees,
                        report.trees,
                        report.bytes as f64 / (1024.0 * 1024.0),
                        json_bytes
                    ));
                }
                let trees =
                    crate::tree::forest::ForestScene::build_export_at_with_variation_and_materials(
                        &input.params,
                        &input.materials,
                        forest,
                        &input.forest_variation,
                        input.growth,
                        input.forest_lod as usize,
                    );
                let path = input.folder.join("forest.glb");
                let ground = crate::tree::ground::layer(forest);
                let bytes = if input.forest_shared {
                    export::export_forest_glb_shared_with_ground_and_growth(
                        &path,
                        &trees.trees,
                        &input.materials,
                        Some(&ground),
                        &input.growth_bake,
                        &input.growth_age,
                        input.params.seed,
                    )?
                } else {
                    export::export_forest_glb_with_ground_and_growth(
                        &path,
                        &trees.trees,
                        &input.materials,
                        Some(&ground),
                        &input.growth_bake,
                        &input.growth_age,
                        input.params.seed,
                    )?
                };
                let json_path = input.folder.join("forest.json");
                export::export_forest_json_with(&json_path, forest, &trees.trees)?;
                return Ok(format!(
                    "{}, {} trees at LOD{}, {} mesh{}, {} nodes, {:.1} MB, forest.json",
                    path.display(),
                    trees.len(),
                    input.forest_lod,
                    if input.forest_shared { 1 } else { trees.len() },
                    if input.forest_shared { " (shared)" } else { "" },
                    trees.len(),
                    bytes as f64 / (1024.0 * 1024.0)
                ));
            }
            let path = input.folder.join(format!("{}.glb", input.name));
            let props =
                crate::tree::props::scene_props(&input.ground_props, &input.params, &baked_tree);
            export::export_gltf_scene_with_animations_and_age(
                &path,
                &baked_tree,
                props.as_ref(),
                &single_materials,
                &input.wind,
                &input.wind_bake,
                input.params.seed,
                &input.growth_bake,
                &input.growth_age,
            )?;
            Ok(format!("{}, {}{shadow}", path.display(), size_note(&path)))
        }
        ExportKind::Lods => {
            let manifest = export::export_lod_set(
                &input.folder,
                &input.name,
                &baked_lods,
                &single_materials,
                input.billboard.as_ref(),
            )?;
            // The collision proxy goes in the same folder and in lod.json.
            let collision = format!("{}_collision.glb", input.name);
            let hulls = export::collision::export_collision(
                &input.folder.join(&collision),
                &baked_tree,
                &input.params,
                &single_materials,
            )?;
            export::lods::add_collision(&input.folder, &collision)?;
            Ok(format!(
                "{} levels and {} collision boxes to {}{shadow}",
                manifest.lods.len(),
                hulls,
                input.folder.display()
            ))
        }
        ExportKind::Billboard => {
            // Bake one when the app has none, so the row always works.
            let baked;
            let billboard = match &input.billboard {
                Some(billboard) => billboard,
                None => {
                    baked = crate::billboard::bake_with_settings(
                        &input.tree,
                        &single_materials,
                        input.billboard_planes.clamp(1, 3),
                        crate::billboard::BillboardSettings {
                            views: input.billboard_views,
                            atlas_size: input.billboard_atlas_size,
                        },
                    )?;
                    &baked
                }
            };
            let path = input.folder.join(format!("{}_billboard.glb", input.name));
            export::billboard::export_billboard(&path, billboard)?;
            Ok(format!("{}, {}{shadow}", path.display(), size_note(&path)))
        }
        ExportKind::Collision => {
            let path = input.folder.join(format!("{}_collision.glb", input.name));
            let hulls = export::collision::export_collision(
                &path,
                &input.tree,
                &input.params,
                &input.materials,
            )?;
            Ok(format!(
                "{}, {} tapered boxes, {}",
                path.display(),
                hulls,
                size_note(&path)
            ))
        }
        ExportKind::WindSamples => {
            let path = input.folder.join("wind_samples.json");
            let set = crate::wind_samples::build_with(&input.wind);
            crate::wind_samples::save(&path, &set)?;
            Ok(format!(
                "{} samples to {}{shadow}",
                set.samples.len(),
                path.display()
            ))
        }
    }
}

fn size_note(path: &std::path::Path) -> String {
    match std::fs::metadata(path) {
        Ok(meta) => format!("{:.1} MB", meta.len() as f64 / (1024.0 * 1024.0)),
        Err(_) => "size unknown".to_owned(),
    }
}
