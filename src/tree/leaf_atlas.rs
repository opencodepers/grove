//! A 2x2 multi-texture leaf atlas with normal and roughness maps.
//!
//! Up to four leaf images go into one atlas, one image per cell. The leaf
//! geometry bakes the cell into its UVs, so the renderer and the exporters all
//! read the same atlas image. When the scene gives one leaf image, the atlas
//! builds four cell variants from it, so every cell holds its own leaf picture.
//!
//! The normal map comes from the brightness of each leaf image, and the
//! roughness map from its alpha and colour. Missing cells are filled with a
//! copy of the images, so the whole 2x2 image is always safe to sample.

use crate::model::Materials;
use image::{Rgba, RgbaImage};

/// Columns in the leaf atlas.
pub const ATLAS_COLUMNS: u32 = 2;
/// Rows in the leaf atlas.
pub const ATLAS_ROWS: u32 = 2;
/// Cells in the leaf atlas.
pub const ATLAS_CELLS: u32 = 4;

/// One leaf atlas and its maps.
#[derive(Clone, Debug, PartialEq)]
pub struct LeafAtlas {
    pub width: u32,
    pub height: u32,
    /// How many source images were packed.
    pub count: usize,
    /// The atlas rectangle of each source image: x, y, width, height.
    pub cells: Vec<[u32; 4]>,
    pub columns: u32,
    pub rows: u32,
    /// The composed 2x2 leaf image.
    pub image: RgbaImage,
    /// The normal map of the atlas, built from image brightness.
    pub normal: RgbaImage,
    /// The roughness map of the atlas, built from alpha and colour.
    pub roughness: RgbaImage,
}

impl LeafAtlas {
    /// Pack up to four images into one 2x2 atlas. Every image gets a cell of
    /// its own; the cell is the largest image, so no texture is cropped.
    pub fn pack(images: &[RgbaImage]) -> Self {
        if images.is_empty() {
            return Self::empty();
        }
        let cell = images
            .iter()
            .map(|image| image.width().max(image.height()))
            .max()
            .unwrap_or(64)
            .max(1);
        let count = images.len();
        let columns = if count <= ATLAS_CELLS as usize {
            ATLAS_COLUMNS
        } else {
            ((count as f32).sqrt().ceil() as u32).max(1)
        };
        let rows = if count <= ATLAS_CELLS as usize {
            ATLAS_ROWS
        } else {
            (count as u32).div_ceil(columns).max(1)
        };
        let width = columns * cell;
        let height = rows * cell;
        let mut cells = Vec::with_capacity(count);
        for index in 0..count {
            let column = index as u32 % columns;
            let row = index as u32 / columns;
            cells.push([column * cell, row * cell, cell, cell]);
        }

        // Fill every grid slot, so a single image still fills the 2x2 atlas
        // and the shader can always sample the cell it was given.
        let mut image = RgbaImage::from_pixel(width, height, Rgba([0, 0, 0, 0]));
        for slot in 0..(columns * rows) {
            let source = &images[slot as usize % count];
            let column = slot % columns;
            let row = slot / columns;
            let origin_x = column * cell;
            let origin_y = row * cell;
            for y in 0..cell {
                let sy = (y * source.height() / cell).min(source.height() - 1);
                for x in 0..cell {
                    let sx = (x * source.width() / cell).min(source.width() - 1);
                    image.put_pixel(origin_x + x, origin_y + y, *source.get_pixel(sx, sy));
                }
            }
        }

        let normal = normal_map(&image, columns, rows, cell);
        let roughness = roughness_map(&image, columns, rows, cell);
        Self {
            width,
            height,
            count,
            cells,
            columns,
            rows,
            image,
            normal,
            roughness,
        }
    }

    fn empty() -> Self {
        let width = 64;
        let height = 64;
        let image = RgbaImage::from_pixel(width, height, Rgba([255, 255, 255, 255]));
        let normal = RgbaImage::from_pixel(width, height, Rgba([128, 128, 255, 255]));
        let roughness = RgbaImage::from_pixel(width, height, Rgba([255, 255, 255, 255]));
        Self {
            width,
            height,
            count: 0,
            cells: Vec::new(),
            columns: ATLAS_COLUMNS,
            rows: ATLAS_ROWS,
            image,
            normal,
            roughness,
        }
    }

    /// Load and pack the given paths. A path that cannot be read is skipped.
    pub fn pack_paths(paths: &[String]) -> Self {
        let images: Vec<RgbaImage> = paths
            .iter()
            .filter(|path| !path.trim().is_empty())
            .filter_map(|path| crate::assets::read_rgba(path).ok())
            .collect();
        Self::pack(&images)
    }

    /// Build a 2x2 atlas from one leaf image. Cell 0 keeps the image as it is;
    /// cells 1, 2 and 3 hold colour variants of it, so each cell has its own
    /// leaf picture.
    pub fn from_source(image: RgbaImage) -> Self {
        let variants = cell_variants(&image);
        Self::pack(&variants)
    }

    /// Load one leaf image and build its 2x2 atlas.
    pub fn from_path(path: &str) -> Result<Self, String> {
        let image = crate::assets::read_rgba(path)
            .map_err(|e| format!("Cannot load leaf image {path}: {e}"))?;
        Ok(Self::from_source(image))
    }

    /// The atlas of the active leaf texture. A missing texture falls back to
    /// the built-in leaf image, so the panel always has an atlas to show.
    pub fn report_for(materials: &Materials) -> Self {
        let path = materials.leaf_texture.trim();
        if !path.is_empty()
            && let Ok(atlas) = Self::from_path(path)
        {
            return atlas;
        }
        let default = if materials.leaf_texture.trim().is_empty() {
            "assets/textures/leaf.png"
        } else {
            ""
        };
        if !default.is_empty()
            && let Ok(atlas) = Self::from_path(default)
        {
            return atlas;
        }
        Self::from_source(default_leaf_image())
    }

    /// The atlas rectangle of one cell, from the grid. Cells outside the grid
    /// wrap around it, so the four card cells always have a rectangle.
    pub fn cell_rect(&self, index: u32) -> [u32; 4] {
        let cell_width = self.width / self.columns.max(1);
        let cell_height = self.height / self.rows.max(1);
        let column = index % self.columns.max(1);
        let row = (index / self.columns.max(1)) % self.rows.max(1);
        [
            column * cell_width,
            row * cell_height,
            cell_width,
            cell_height,
        ]
    }

    /// Map a local UV in 0..1 into the cell `index`.
    pub fn cell_uv(&self, index: u32, uv: [f32; 2]) -> [f32; 2] {
        let columns = self.columns.max(1) as f32;
        let rows = self.rows.max(1) as f32;
        let column = (index % self.columns.max(1)) as f32;
        let row = ((index / self.columns.max(1)) % self.rows.max(1)) as f32;
        [(column + uv[0]) / columns, (row + uv[1]) / rows]
    }

    /// A short label for the Output panel.
    pub fn label(&self) -> String {
        format!(
            "Leaf atlas {}×{} · {} texture{} · {}×{} cells",
            self.width,
            self.height,
            self.count,
            if self.count == 1 { "" } else { "s" },
            self.columns,
            self.rows
        )
    }
}

/// Four leaf pictures from one image: the original and three colour variants.
fn cell_variants(image: &RgbaImage) -> Vec<RgbaImage> {
    // Each variant is a colour scale on rgb and keeps alpha as it is.
    let scales = [
        [1.0, 1.0, 1.0],
        [0.78, 1.02, 0.76],
        [1.22, 0.96, 0.42],
        [0.68, 0.84, 0.90],
    ];
    scales
        .iter()
        .map(|scale| {
            let mut variant = image.clone();
            for pixel in variant.pixels_mut() {
                for channel in 0..3 {
                    pixel[channel] = (pixel[channel] as f32 * scale[channel])
                        .round()
                        .clamp(0.0, 255.0) as u8;
                }
            }
            variant
        })
        .collect()
}

/// A plain leaf sprite, used when no leaf texture is set and the default
/// image cannot be read.
pub fn default_leaf_image() -> RgbaImage {
    let size = 64u32;
    let mut image = RgbaImage::from_pixel(size, size, Rgba([0, 0, 0, 0]));
    for y in 0..size {
        for x in 0..size {
            let px = (x as f32 + 0.5) / size as f32 * 2.0 - 1.0;
            let py = (y as f32 + 0.5) / size as f32 * 2.0 - 1.0;
            // An oval leaf with a small tip, plus a lighter midrib.
            let width = 0.62 * (1.0 - py * py).max(0.0).sqrt();
            if py.abs() <= 0.92 && px.abs() <= width {
                let rib = (px.abs() < 0.035).then_some(28u8).unwrap_or(0);
                let edge = (px.abs() / width.max(1e-4)).clamp(0.0, 1.0);
                let shade = 1.0 - edge * 0.22;
                image.put_pixel(
                    x,
                    y,
                    Rgba([
                        (62.0 * shade + rib as f32).min(255.0) as u8,
                        (138.0 * shade + rib as f32).min(255.0) as u8,
                        (48.0 * shade + rib as f32 * 0.6).min(255.0) as u8,
                        255,
                    ]),
                );
            }
        }
    }
    image
}

/// Build the normal map from the brightness of every cell. Brightness slopes
/// become the red and green channels, and blue points out of the leaf.
fn normal_map(image: &RgbaImage, columns: u32, rows: u32, cell: u32) -> RgbaImage {
    let mut map = RgbaImage::from_pixel(
        image.width().max(1),
        image.height().max(1),
        Rgba([128, 128, 255, 255]),
    );
    if cell == 0 || image.width() == 0 || image.height() == 0 {
        return map;
    }
    let brightness = |x: u32, y: u32, origin_x: u32, origin_y: u32| -> f32 {
        let spare_x = columns * cell;
        let spare_y = rows * cell;
        if origin_x + x >= spare_x || origin_y + y >= spare_y {
            return 0.0;
        }
        let pixel = image.get_pixel(origin_x + x, origin_y + y);
        if pixel[3] == 0 {
            // Cut-out texels read as a mid tone, not black: the splits and the
            // leaf edge then get a gentle slope instead of a cliff that would
            // tilt the shading normal backwards near every hole.
            return 0.45;
        }
        let l =
            (0.299 * pixel[0] as f32 + 0.587 * pixel[1] as f32 + 0.114 * pixel[2] as f32) / 255.0;
        l
    };
    let strength = 1.4f32;
    for row in 0..rows {
        for column in 0..columns {
            let origin_x = column * cell;
            let origin_y = row * cell;
            for y in 0..cell {
                for x in 0..cell {
                    let left = brightness(x.saturating_sub(1), y, origin_x, origin_y);
                    let right = brightness((x + 1).min(cell - 1), y, origin_x, origin_y);
                    let up = brightness(x, y.saturating_sub(1), origin_x, origin_y);
                    let down = brightness(x, (y + 1).min(cell - 1), origin_x, origin_y);
                    let dx = (right - left) * strength;
                    let dy = (down - up) * strength;
                    let normal = glam::Vec3::new(-dx, -dy, 1.0).normalize_or_zero();
                    let px = origin_x + x;
                    let py = origin_y + y;
                    if px < map.width() && py < map.height() {
                        map.put_pixel(
                            px,
                            py,
                            Rgba([
                                ((normal.x * 0.5 + 0.5) * 255.0).round().clamp(0.0, 255.0) as u8,
                                ((normal.y * 0.5 + 0.5) * 255.0).round().clamp(0.0, 255.0) as u8,
                                ((normal.z * 0.5 + 0.5) * 255.0).round().clamp(0.0, 255.0) as u8,
                                255,
                            ]),
                        );
                    }
                }
            }
        }
    }
    map
}

/// Build the roughness map from alpha and colour. Opaque, brighter leaves are
/// waxy and smooth; dark or see-through pixels are rough.
fn roughness_map(image: &RgbaImage, columns: u32, rows: u32, cell: u32) -> RgbaImage {
    let mut map = RgbaImage::from_pixel(
        image.width().max(1),
        image.height().max(1),
        Rgba([255, 255, 255, 255]),
    );
    if cell == 0 || image.width() == 0 || image.height() == 0 {
        return map;
    }
    for row in 0..rows {
        for column in 0..columns {
            let origin_x = column * cell;
            let origin_y = row * cell;
            for y in 0..cell {
                for x in 0..cell {
                    let px = origin_x + x;
                    let py = origin_y + y;
                    if px >= image.width() || py >= image.height() {
                        continue;
                    }
                    let pixel = image.get_pixel(px, py);
                    let alpha = pixel[3] as f32 / 255.0;
                    let brightness = (0.299 * pixel[0] as f32
                        + 0.587 * pixel[1] as f32
                        + 0.114 * pixel[2] as f32)
                        / 255.0;
                    let value =
                        (0.32 + 0.48 * (1.0 - brightness) + 0.35 * (1.0 - alpha)).clamp(0.0, 1.0);
                    let byte = (value * 255.0).round() as u8;
                    map.put_pixel(px, py, Rgba([byte, byte, byte, 255]));
                }
            }
        }
    }
    map
}
