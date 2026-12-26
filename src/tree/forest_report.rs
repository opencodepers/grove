//! Triangle and mesh counts of a forest export, before any file is written.

use crate::model::TreeParams;
use crate::tree::forest::{ForestParams, ForestScene, ForestVariation};

/// What a forest export at one LOD holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ForestReport {
    /// Trees placed in the forest.
    pub trees: usize,
    /// The LOD every tree was built at.
    pub lod: usize,
    /// Triangle count of every tree together.
    pub triangles: usize,
    /// Triangles of the bark parts together.
    pub bark_triangles: usize,
    /// Triangles of the leaf parts together.
    pub leaf_triangles: usize,
    /// Triangles of the one shared tree mesh (write every tree separately uses
    /// the full total instead).
    pub shared_triangles: usize,
    /// Meshes in a shared-mesh export: one when there is a tree.
    pub shared_meshes: usize,
    /// Meshes in a write-every-tree-separately export: one per tree.
    pub separate_meshes: usize,
}

impl ForestReport {
    /// One short line with the tree and triangle counts.
    pub fn line(&self) -> String {
        format!(
            "{} trees at LOD{} · {} triangles · {} leaf",
            self.trees, self.lod, self.triangles, self.leaf_triangles
        )
    }

    /// One compact line for the Forest panel.
    pub fn summary(&self) -> String {
        format!(
            "{} trees · LOD{} · {} tris · {} leaf",
            self.trees, self.lod, self.triangles, self.leaf_triangles
        )
    }
}

/// Build every tree at `lod` and add up the triangles, before the export.
pub fn report_at(
    params: &TreeParams,
    forest: &ForestParams,
    growth: f32,
    lod: usize,
) -> ForestReport {
    let scene = ForestScene::build_export_at(params, forest, growth, lod);
    report_scene(scene, lod)
}

/// The same, with species variation applied to every tree.
pub fn report_at_with_variation(
    params: &TreeParams,
    forest: &ForestParams,
    variation: &ForestVariation,
    growth: f32,
    lod: usize,
) -> ForestReport {
    let scene = ForestScene::build_export_at_with_variation(params, forest, variation, growth, lod);
    report_scene(scene, lod)
}

fn report_scene(scene: crate::tree::forest::ForestScene, lod: usize) -> ForestReport {
    let mut bark_triangles = 0;
    let mut leaf_triangles = 0;
    let mut separate_meshes = 0;
    let mut shared_triangles = 0;
    for tree in &scene.trees {
        let bark = tree.mesh.bark.indices.len() / 3;
        let leaves = tree.mesh.leaves.indices.len() / 3;
        bark_triangles += bark;
        leaf_triangles += leaves;
        if bark + leaves > 0 {
            separate_meshes += 1;
            if shared_triangles == 0 {
                shared_triangles = bark + leaves;
            }
        }
    }
    ForestReport {
        trees: scene.len(),
        lod: scene.trees.first().map(|tree| tree.level).unwrap_or(lod),
        triangles: bark_triangles + leaf_triangles,
        bark_triangles,
        leaf_triangles,
        shared_triangles,
        shared_meshes: usize::from(separate_meshes > 0),
        separate_meshes,
    }
}
