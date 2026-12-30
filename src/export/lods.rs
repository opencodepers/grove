//! Game export: one GLB per LOD, an optional billboard GLB, and a small
//! `lod.json` manifest.

use crate::billboard::{Billboard, BillboardMeta};
use crate::export::billboard::export_billboard;
use crate::export::gltf::export_gltf_named;
use crate::lod::{LOD_COUNT, billboard_screen_size, screen_sizes};
use crate::mesh::TreeMesh;
use crate::model::Materials;
use crate::tree::lod_materials::LodMaterialRecord;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

/// Version written into `lod.json`.
pub const LOD_MANIFEST_VERSION: u32 = 1;

/// The manifest that tells an engine which file to use and when.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LodManifest {
    pub version: u32,
    pub lods: Vec<LodEntry>,
    /// The collision proxy file in the same folder, when the set has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub collision: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LodEntry {
    /// File name inside the same folder.
    pub file: String,
    pub triangles: usize,
    /// Screen height fraction where this level takes over; 0 is the last one.
    pub screen_size: f32,
    /// `"billboard"` on the last entry when the set has a baked billboard.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    /// Atlas layout and view angles for a billboard entry.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub billboard: Option<BillboardMeta>,
    /// The resolved per-LOD materials this level was exported with.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub materials: Option<LodMaterialRecord>,
}

impl LodEntry {
    pub fn is_billboard(&self) -> bool {
        self.kind.as_deref() == Some("billboard")
    }
}

/// Write `<stem>_LOD0.glb`, `<stem>_LOD1.glb`, ... and `lod.json` to
/// `directory`. The node inside each file is named after its LOD. When a
/// `billboard` is given, it is written as `<stem>_billboard.glb` and listed
/// last, at screen size 0.
pub fn export_lod_set(
    directory: &Path,
    stem: &str,
    lods: &[TreeMesh],
    materials: &Materials,
    billboard: Option<&Billboard>,
) -> Result<LodManifest, String> {
    let stem = stem.trim();
    if stem.is_empty() || stem.contains(['/', '\\']) {
        return Err("The export name must be a plain file name.".to_owned());
    }
    if lods.is_empty() || lods.len() > LOD_COUNT as usize {
        return Err(format!(
            "A LOD set needs 1 to {LOD_COUNT} levels, not {}.",
            lods.len()
        ));
    }
    fs::create_dir_all(directory)
        .map_err(|e| format!("Cannot create {}: {e}", directory.display()))?;

    let sizes = screen_sizes(lods.len() as u32);
    let mut entries = Vec::with_capacity(lods.len() + 1);
    let mut lod0_normals: Option<(String, String)> = None;
    for (level, tree) in lods.iter().enumerate() {
        let file = format!("{stem}_LOD{level}.glb");
        // Each LOD file carries its own per-LOD materials: bark and leaf
        // colour, roughness and leaf cards. LOD 0's bake is written first.
        let level_materials = materials.for_lod(level);
        let level_stem = format!("{stem}_LOD{level}");
        export_gltf_named(
            &directory.join(&file),
            tree,
            &level_materials,
            &format!("LOD{level}"),
        )?;
        let level_normals = if level_materials.bakes.clamped().normal_map {
            let names = crate::tree::bake::normal_file_names(&level_stem);
            if level == 0 {
                lod0_normals = Some(names.clone());
            } else if materials.material_for_lod(level).bake_source
                == crate::tree::lod_materials::LodBakeSource::Lod0
                && let Some((bark0, leaf0)) = &lod0_normals
            {
                // This level reuses LOD 0's normal maps: the level's own
                // baked files take LOD 0's pixels.
                let _ = fs::copy(directory.join(bark0), directory.join(&names.0));
                let _ = fs::copy(directory.join(leaf0), directory.join(&names.1));
            }
            Some(names)
        } else {
            None
        };
        let mut record = materials.lod_record(level);
        let _ = level_normals;
        entries.push(LodEntry {
            file,
            triangles: tree.triangle_count(),
            screen_size: sizes[level],
            kind: None,
            billboard: None,
            materials: Some(std::mem::replace(&mut record, materials.lod_record(level))),
        });
    }

    if let Some(billboard) = billboard {
        let file = format!("{stem}_billboard.glb");
        export_billboard(&directory.join(&file), billboard)?;
        entries.push(LodEntry {
            file,
            triangles: billboard.triangle_count(),
            screen_size: billboard_screen_size(lods.len() as u32),
            kind: Some("billboard".to_owned()),
            // The 1-view export keeps the old manifest shape. Multi-view
            // atlases add the grid and angles the engine lookup needs.
            billboard: (billboard.views > 1).then(|| billboard.metadata()),
            materials: Some(materials.lod_record(0)),
        });
    }

    let manifest = LodManifest {
        version: LOD_MANIFEST_VERSION,
        lods: entries,
        collision: None,
    };
    let json = serde_json::to_string_pretty(&manifest)
        .map_err(|e| format!("Cannot write the LOD manifest: {e}"))?;
    fs::write(directory.join("lod.json"), json)
        .map_err(|e| format!("Cannot write lod.json: {e}"))?;
    Ok(manifest)
}

/// Add the collision file to an existing `lod.json`, so an importer reads one
/// manifest.
pub fn add_collision(directory: &Path, file: &str) -> Result<(), String> {
    let path = directory.join("lod.json");
    let text = fs::read_to_string(&path).map_err(|e| format!("Cannot read lod.json: {e}"))?;
    let mut manifest: LodManifest =
        serde_json::from_str(&text).map_err(|e| format!("Cannot read lod.json: {e}"))?;
    manifest.collision = Some(file.to_owned());
    let json = serde_json::to_string_pretty(&manifest)
        .map_err(|e| format!("Cannot write the LOD manifest: {e}"))?;
    fs::write(&path, json).map_err(|e| format!("Cannot write lod.json: {e}"))
}
