//! A small leaf-texture atlas and its reported size.
//!
//! The packer puts every texture in a square cell and lays the cells out in a
//! near-square grid. The Output panel shows the resulting size, so the atlas is
//! visible before an export.

use crate::model::Materials;
use image::RgbaImage;

/// One packed leaf atlas.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LeafAtlas {
    pub width: u32,
    pub height: u32,
    pub count: usize,
    /// The atlas rectangle of each texture: x, y, width, height.
    pub cells: Vec<[u32; 4]>,
}

impl LeafAtlas {
    /// Pack images into one atlas. The cell is the largest image, so no texture
    /// is cropped.
    pub fn pack(images: &[RgbaImage]) -> Self {
        if images.is_empty() {
            return Self {
                width: 64,
                height: 64,
                count: 0,
                cells: Vec::new(),
            };
        }
        let cell = images
            .iter()
            .map(|image| image.width().max(image.height()))
            .max()
            .unwrap_or(64)
            .max(1);
        let count = images.len();
        let columns = (count as f32).sqrt().ceil() as u32;
        let columns = columns.max(1);
        let rows = (count as u32).div_ceil(columns).max(1);
        let mut cells = Vec::with_capacity(count);
        for index in 0..count {
            let column = index as u32 % columns;
            let row = index as u32 / columns;
            cells.push([column * cell, row * cell, cell, cell]);
        }
        Self {
            width: columns * cell,
            height: rows * cell,
            count,
            cells,
        }
    }

    /// Load and pack the given paths. A path that cannot be read is skipped.
    pub fn pack_paths(paths: &[String]) -> Self {
        let images: Vec<RgbaImage> = paths
            .iter()
            .filter(|path| !path.trim().is_empty())
            .filter_map(|path| image::open(path).ok())
            .map(|image| image.to_rgba8())
            .collect();
        Self::pack(&images)
    }

    /// The atlas of the active leaf texture. A missing texture falls back to the
    /// built-in leaf image, so the panel always has a size to show.
    pub fn report_for(materials: &Materials) -> Self {
        let path = if materials.leaf_texture.trim().is_empty() {
            "assets/textures/leaf.png".to_owned()
        } else {
            materials.leaf_texture.clone()
        };
        let atlas = Self::pack_paths(&[path]);
        if atlas.count == 0 {
            Self {
                width: 64,
                height: 64,
                count: 1,
                cells: vec![[0, 0, 64, 64]],
            }
        } else {
            atlas
        }
    }

    /// A short label for the Output panel.
    pub fn label(&self) -> String {
        format!(
            "Leaf atlas {}×{} · {} texture{}",
            self.width,
            self.height,
            self.count,
            if self.count == 1 { "" } else { "s" }
        )
    }
}
