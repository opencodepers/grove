//! Texture atlas baker for forests: one bark atlas and one leaf atlas hold
//! every texture of the forest, and every tree's UVs move into its tile.
//!
//! The packer keeps a ring of `padding` pixels around each tile. The ring
//! repeats the tile's edge pixels, so a mipmap or a bilinear sample never
//! reads a neighbour tile. UVs wrap inside the tile content, and the baked
//! materials sample with clamp-to-edge.
//!
//! The baked forest export writes one `bark` material and one `leaves`
//! material with the two atlas images. The plain forest export still writes
//! one material pair per species for anyone who does not bake.

use crate::export::forest::{tree_name_for, tree_node, tree_primitives};
use crate::export::gltf::{add_view, to_glb};
use crate::model::{Materials, TreeParams, srgb_to_linear};
use crate::tree::forest::{
    ForestParams, ForestScene, ForestTree, ForestVariation, species_materials,
};
use image::{Rgba, RgbaImage};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::fmt::Write as _;
use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, channel};

/// Default padding in pixels kept on every side of a tile.
pub const DEFAULT_PADDING: u32 = 8;
/// Default largest atlas side in pixels.
pub const DEFAULT_MAX_SIZE: u32 = 4096;
/// A source tile larger than this is scaled down before packing.
pub const MAX_TILE_SIZE: u32 = 1024;
/// Size of a flat colour tile for a species with no texture.
pub const FLAT_TILE_SIZE: u32 = 32;

/// Packing and size settings of one atlas bake.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AtlasOptions {
    /// Padding pixels kept on every side of every tile.
    pub padding: u32,
    /// Largest atlas side in pixels.
    pub max_size: u32,
}

impl Default for AtlasOptions {
    fn default() -> Self {
        Self {
            padding: DEFAULT_PADDING,
            max_size: DEFAULT_MAX_SIZE,
        }
    }
}

impl AtlasOptions {
    /// Keep the values in ranges the packer and the GPU can use.
    pub fn clamped(self) -> Self {
        Self {
            padding: self.padding.min(64),
            max_size: self.max_size.clamp(128, 8192),
        }
    }
}

/// One texture to pack: a stable key and the content size in pixels.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TileRequest {
    pub key: String,
    pub width: u32,
    pub height: u32,
}

/// One packed tile: the content rectangle inside the atlas and its padding.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AtlasTile {
    pub key: String,
    /// Left edge of the content, in pixels from the atlas left.
    pub x: u32,
    /// Top edge of the content, in pixels from the atlas top.
    pub y: u32,
    pub width: u32,
    pub height: u32,
    /// Padding pixels kept on every side of the content.
    pub padding: u32,
}

impl AtlasTile {
    /// The padded rectangle `[x, y, width, height]` the tile owns.
    pub fn padded(&self) -> [u32; 4] {
        [
            self.x - self.padding,
            self.y - self.padding,
            self.width + 2 * self.padding,
            self.height + 2 * self.padding,
        ]
    }

    /// True when `uv` in atlas space lands inside this tile's padded area.
    pub fn contains_uv(&self, uv: [f32; 2], atlas_width: u32, atlas_height: u32) -> bool {
        let [px, py, pw, ph] = self.padded();
        let x = uv[0] * atlas_width as f32;
        let y = uv[1] * atlas_height as f32;
        let margin = 1e-3;
        x >= px as f32 - margin
            && x <= (px + pw) as f32 + margin
            && y >= py as f32 - margin
            && y <= (py + ph) as f32 + margin
    }
}

/// The packed atlas size and every tile in it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AtlasLayout {
    pub width: u32,
    pub height: u32,
    pub padding: u32,
    pub tiles: Vec<AtlasTile>,
}

impl AtlasLayout {
    /// The tile with this key, when the atlas holds it.
    pub fn tile(&self, key: &str) -> Option<&AtlasTile> {
        self.tiles.iter().find(|tile| tile.key == key)
    }
}

/// Pack tiles into a power-of-two atlas. Tiles never overlap, every tile and
/// its padding stay inside the atlas, and the padding is at least `padding`
/// pixels between any two content rectangles.
pub fn pack_tiles(
    requests: &[TileRequest],
    padding: u32,
    max_size: u32,
) -> Result<AtlasLayout, String> {
    if requests.is_empty() {
        return Err("There are no textures to pack into an atlas.".to_owned());
    }
    let max_size = max_size.clamp(16, 16_384);
    if padding > max_size / 4 {
        return Err(format!(
            "The atlas padding {padding} is too large for a {max_size} pixel atlas."
        ));
    }
    for request in requests {
        if request.width == 0 || request.height == 0 {
            return Err(format!("The texture {} has no pixels.", request.key));
        }
        if request.width + 2 * padding > max_size || request.height + 2 * padding > max_size {
            return Err(format!(
                "The texture {} ({}×{}) with {padding} px padding is larger than a {max_size}×{max_size} atlas.",
                request.key, request.width, request.height
            ));
        }
    }

    // Tallest first, then widest, so shelves stay even. The index breaks ties,
    // so the same requests always give the same layout.
    let mut order: Vec<usize> = (0..requests.len()).collect();
    order.sort_by(|&a, &b| {
        requests[b]
            .height
            .cmp(&requests[a].height)
            .then(requests[b].width.cmp(&requests[a].width))
            .then(a.cmp(&b))
    });

    let widest = requests
        .iter()
        .map(|request| request.width + 2 * padding)
        .max()
        .unwrap_or(1);
    let mut candidate = widest.max(1).next_power_of_two().max(16);
    let mut best: Option<(u32, u32, Vec<[u32; 2]>)> = None;
    while candidate <= max_size {
        if let Some((height, origins)) = shelf_pack(requests, &order, candidate, padding, max_size)
        {
            let area = candidate as u64 * height as u64;
            let better = match &best {
                None => true,
                Some((best_width, best_height, _)) => {
                    let best_area = *best_width as u64 * *best_height as u64;
                    area < best_area
                        || (area == best_area
                            && candidate.max(height) < (*best_width).max(*best_height))
                }
            };
            if better {
                best = Some((candidate, height, origins));
            }
        }
        match candidate.checked_mul(2) {
            Some(next) => candidate = next,
            None => break,
        }
    }
    let Some((width, height, origins)) = best else {
        return Err(format!(
            "The textures need more than a {max_size}×{max_size} atlas. Use fewer or smaller textures, or raise the atlas size."
        ));
    };

    let mut tiles = Vec::with_capacity(requests.len());
    for (index, request) in requests.iter().enumerate() {
        let [px, py] = origins[index];
        tiles.push(AtlasTile {
            key: request.key.clone(),
            x: px + padding,
            y: py + padding,
            width: request.width,
            height: request.height,
            padding,
        });
    }
    Ok(AtlasLayout {
        width,
        height,
        padding,
        tiles,
    })
}

/// Shelf packing into rows of the fixed width `width`. Returns the rounded
/// atlas height and the padded origin of each request, or `None` when the
/// shelves do not fit inside `max_size`.
fn shelf_pack(
    requests: &[TileRequest],
    order: &[usize],
    width: u32,
    padding: u32,
    max_size: u32,
) -> Option<(u32, Vec<[u32; 2]>)> {
    let mut origins = vec![[0u32; 2]; requests.len()];
    let mut x = 0u32;
    let mut y = 0u32;
    let mut shelf_height = 0u32;
    for &index in order {
        let padded_width = requests[index].width + 2 * padding;
        let padded_height = requests[index].height + 2 * padding;
        if padded_width > width {
            return None;
        }
        if x + padded_width > width {
            y = y.checked_add(shelf_height)?;
            x = 0;
            shelf_height = 0;
        }
        if y + padded_height > max_size {
            return None;
        }
        origins[index] = [x, y];
        x += padded_width;
        shelf_height = shelf_height.max(padded_height);
    }
    let total = y.checked_add(shelf_height)?;
    let height = total.max(1).next_power_of_two();
    if height > max_size {
        return None;
    }
    Some((height, origins))
}

/// Build the atlas image for a layout. `images` is in the same order as
/// `layout.tiles`. Each tile's padding repeats its edge pixels, so mipmaps do
/// not bleed between tiles.
pub fn render_atlas(layout: &AtlasLayout, images: &[RgbaImage]) -> Result<RgbaImage, String> {
    if images.len() != layout.tiles.len() {
        return Err(format!(
            "The atlas layout holds {} tiles but {} images were given.",
            layout.tiles.len(),
            images.len()
        ));
    }
    let mut atlas = RgbaImage::from_pixel(layout.width, layout.height, Rgba([0, 0, 0, 0]));
    for (tile, image) in layout.tiles.iter().zip(images) {
        if image.width() != tile.width || image.height() != tile.height {
            return Err(format!(
                "The tile {} is {}×{} but its image is {}×{}.",
                tile.key,
                tile.width,
                tile.height,
                image.width(),
                image.height()
            ));
        }
        let padding = tile.padding as i64;
        let origin_x = tile.x as i64 - padding;
        let origin_y = tile.y as i64 - padding;
        let padded_width = tile.width as i64 + padding * 2;
        let padded_height = tile.height as i64 + padding * 2;
        let max_x = tile.width as i64 - 1;
        let max_y = tile.height as i64 - 1;
        for py in 0..padded_height {
            let sy = (py - padding).clamp(0, max_y) as u32;
            for px in 0..padded_width {
                let sx = (px - padding).clamp(0, max_x) as u32;
                let pixel = *image.get_pixel(sx, sy);
                atlas.put_pixel((origin_x + px) as u32, (origin_y + py) as u32, pixel);
            }
        }
    }
    Ok(atlas)
}

/// One baked atlas image with the tiles that went into it.
#[derive(Clone, Debug)]
pub struct BakedAtlas {
    pub image: RgbaImage,
    pub layout: AtlasLayout,
    pub tiles: Vec<BakedTile>,
}

/// What one atlas tile holds: its source texture, the species that use it and
/// where its content sits in the atlas.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BakedTile {
    pub key: String,
    /// The texture path, or `flat colour` for a species with no texture.
    pub texture: String,
    pub species: Vec<String>,
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
    pub padding: u32,
}

impl BakedAtlas {
    pub fn width(&self) -> u32 {
        self.layout.width
    }

    pub fn height(&self) -> u32 {
        self.layout.height
    }

    /// The PNG bytes of the atlas image.
    pub fn png_bytes(&self) -> Result<Vec<u8>, String> {
        encode_png(&self.image)
    }

    /// Write the atlas image to `path` and return the bytes written.
    pub fn save_png(&self, path: &Path) -> Result<u64, String> {
        let bytes = self.png_bytes()?;
        fs::write(path, &bytes).map_err(|e| format!("Cannot write {}: {e}", path.display()))?;
        Ok(bytes.len() as u64)
    }

    /// The tile a species uses in this atlas, when it has one.
    pub fn tile_for_species(&self, species: &str) -> Option<&BakedTile> {
        self.tiles
            .iter()
            .find(|tile| tile.species.iter().any(|name| name == species))
    }
}

/// A forest after the atlas bake: the two atlases, the trees with UVs moved
/// into their tiles, and one shared material pair.
#[derive(Clone, Debug)]
pub struct ForestAtlas {
    pub bark: Option<BakedAtlas>,
    pub leaf: Option<BakedAtlas>,
    /// The trees with every UV inside its atlas tile.
    pub trees: Vec<ForestTree>,
    /// The shared materials of the baked forest (white colour, atlas images).
    pub materials: Materials,
    /// The forest settings and paint strokes that made these trees.
    pub forest: crate::tree::forest::ForestParams,
    /// Number of UV coordinates moved into an atlas tile.
    pub remapped_vertices: usize,
}

impl ForestAtlas {
    pub fn tree_count(&self) -> usize {
        self.trees.len()
    }

    pub fn bark_tiles(&self) -> usize {
        self.bark.as_ref().map_or(0, |atlas| atlas.tiles.len())
    }

    pub fn leaf_tiles(&self) -> usize {
        self.leaf.as_ref().map_or(0, |atlas| atlas.tiles.len())
    }

    pub fn padding(&self) -> u32 {
        self.bark
            .as_ref()
            .or(self.leaf.as_ref())
            .map_or(0, |atlas| atlas.layout.padding)
    }

    /// One plain line that sums up the bake.
    pub fn summary(&self) -> String {
        let bark = self
            .bark
            .as_ref()
            .map(|atlas| format!("{}×{}", atlas.width(), atlas.height()))
            .unwrap_or_else(|| "none".to_owned());
        let leaf = self
            .leaf
            .as_ref()
            .map(|atlas| format!("{}×{}", atlas.width(), atlas.height()))
            .unwrap_or_else(|| "none".to_owned());
        format!(
            "Atlas baked: {} bark tile{} in {bark}, {} leaf tile{} in {leaf}, {} px padding, {} trees, {} UVs remapped.",
            self.bark_tiles(),
            if self.bark_tiles() == 1 { "" } else { "s" },
            self.leaf_tiles(),
            if self.leaf_tiles() == 1 { "" } else { "s" },
            self.padding(),
            self.trees.len(),
            self.remapped_vertices
        )
    }
}

/// True when the forest has at least one bark or leaf texture set.
pub fn forest_has_textures(
    params: &TreeParams,
    materials: &Materials,
    forest: &ForestParams,
) -> bool {
    species_materials(params, materials, forest)
        .iter()
        .any(|(_, materials)| {
            !materials.bark_texture.trim().is_empty() || !materials.leaf_texture.trim().is_empty()
        })
}

/// Bake every bark and leaf texture of `trees` into one atlas per material type
/// and move every tree's UVs into its tile.
pub fn bake_forest_atlas(
    trees: &[ForestTree],
    options: AtlasOptions,
) -> Result<ForestAtlas, String> {
    bake_forest_atlas_with(trees, options, &mut |_| {})
}

/// The same as [`bake_forest_atlas`], with a progress callback for the app.
pub fn bake_forest_atlas_with(
    trees: &[ForestTree],
    options: AtlasOptions,
    report: &mut dyn FnMut(&str),
) -> Result<ForestAtlas, String> {
    let options = options.clamped();
    if trees.is_empty() {
        return Err("The forest holds no tree, so there is nothing to bake.".to_owned());
    }
    let has_any_texture = trees.iter().any(|tree| {
        !tree.materials.bark_texture.trim().is_empty()
            || !tree.materials.leaf_texture.trim().is_empty()
    });
    if !has_any_texture {
        return Err(
            "The forest has no bark or leaf textures to bake. Set a bark or leaf texture on the tree or on a species, then bake again."
                .to_owned(),
        );
    }
    let has_bark = trees.iter().any(|tree| !tree.mesh.bark.is_empty());
    let has_leaf = trees.iter().any(|tree| !tree.mesh.leaves.is_empty());
    if !has_bark && !has_leaf {
        return Err("The forest holds no mesh, so there is nothing to bake.".to_owned());
    }

    let mut sources = SourceCache::default();
    let bark_tiles = if has_bark {
        Some(build_material_atlas(
            trees,
            false,
            &options,
            &mut sources,
            report,
        )?)
    } else {
        None
    };
    let leaf_tiles = if has_leaf {
        Some(build_material_atlas(
            trees,
            true,
            &options,
            &mut sources,
            report,
        )?)
    } else {
        None
    };

    let bark = match bark_tiles {
        Some(tiles) => Some(pack_and_render("bark", tiles, options, report)?),
        None => None,
    };
    let leaf = match leaf_tiles {
        Some(tiles) => Some(pack_and_render("leaf", tiles, options, report)?),
        None => None,
    };

    // One shared material pair: the tile pixels already hold each species
    // colour, so the base colour is white and both tilings are baked in.
    let base = trees[0].materials.clone();
    let materials = Materials {
        bark_color: [1.0, 1.0, 1.0],
        leaf_color: [1.0, 1.0, 1.0],
        bark_texture: String::new(),
        leaf_texture: String::new(),
        bark_tiling: 1.0,
        leaf_tiling: 1.0,
        atlas_cell: None,
        uv_rect: None,
        season_colors: Default::default(),
        snow: trees
            .iter()
            .map(|tree| tree.materials.snow)
            .fold(0.0f32, f32::max),
        ..base
    };

    let mut remapped = trees.to_vec();
    let mut remapped_vertices = 0usize;
    for tree in &mut remapped {
        let source = tree.materials.clone();
        if let (Some(atlas), Some(tile)) = (
            &bark,
            bark_tile_for(&bark, &source).map(|tile| tile.key.as_str()),
        ) {
            remap_bark_uvs(
                &mut tree.mesh.bark.uvs,
                &source,
                atlas.layout.tile(tile).unwrap_or(&atlas.layout.tiles[0]),
                atlas.width(),
                atlas.height(),
            );
            remapped_vertices += tree.mesh.bark.uvs.len();
        }
        if let (Some(atlas), Some(tile)) = (
            &leaf,
            leaf_tile_for(&leaf, &source).map(|tile| tile.key.as_str()),
        ) {
            remap_leaf_uvs(
                &mut tree.mesh.leaves.uvs,
                &source,
                atlas.layout.tile(tile).unwrap_or(&atlas.layout.tiles[0]),
                atlas.width(),
                atlas.height(),
            );
            remapped_vertices += tree.mesh.leaves.uvs.len();
        }
        tree.materials = materials.clone();
    }

    let forest = crate::tree::forest::ForestParams {
        count: remapped.len().clamp(2, 5000) as u32,
        ..crate::tree::forest::ForestParams::default()
    };
    Ok(ForestAtlas {
        bark,
        leaf,
        trees: remapped,
        materials,
        forest,
        remapped_vertices,
    })
}

/// Loaded source textures, so a path shared by several species is read once.
#[derive(Default)]
struct SourceCache {
    bark: HashMap<String, RgbaImage>,
    leaf: HashMap<String, RgbaImage>,
}

impl SourceCache {
    fn load(&mut self, path: &str, leaf: bool) -> Result<RgbaImage, String> {
        let cache = if leaf { &mut self.leaf } else { &mut self.bark };
        if let Some(image) = cache.get(path) {
            return Ok(image.clone());
        }
        let image = crate::assets::read_rgba(path)?;
        cache.insert(path.to_owned(), image.clone());
        Ok(image)
    }
}

/// The tile key of one material. The texture path and the colour decide the
/// pixels, so two species share a tile only when both are the same.
fn tile_key(leaf: bool, materials: &Materials) -> String {
    let kind = if leaf { "leaf" } else { "bark" };
    let (path, color) = if leaf {
        (materials.leaf_texture.trim(), materials.leaf_color)
    } else {
        (materials.bark_texture.trim(), materials.bark_color)
    };
    let color = format!("{:.3},{:.3},{:.3}", color[0], color[1], color[2]);
    if path.is_empty() {
        format!("{kind}|flat|{color}")
    } else {
        format!("{kind}|{path}|{color}")
    }
}

/// The unlit tile pieces for one material type: the source image of each tile
/// and the species that use it.
fn build_material_atlas(
    trees: &[ForestTree],
    leaf: bool,
    _options: &AtlasOptions,
    sources: &mut SourceCache,
    report: &mut dyn FnMut(&str),
) -> Result<Vec<PendingTile>, String> {
    let mut index: HashMap<String, usize> = HashMap::new();
    let mut tiles: Vec<PendingTile> = Vec::new();
    for tree in trees {
        let key = tile_key(leaf, &tree.materials);
        let species = if tree.species_name.trim().is_empty() {
            "current tree".to_owned()
        } else {
            tree.species_name.clone()
        };
        let slot = if let Some(slot) = index.get(&key) {
            *slot
        } else {
            let path = if leaf {
                tree.materials.leaf_texture.trim()
            } else {
                tree.materials.bark_texture.trim()
            };
            let color = if leaf {
                tree.materials.leaf_color
            } else {
                tree.materials.bark_color
            };
            let (image, texture) = if path.is_empty() {
                (flat_tile(color), "flat colour".to_owned())
            } else {
                let source = sources.load(path, leaf).map_err(|e| {
                    format!("Cannot read the {} texture {path}: {e}", kind_name(leaf))
                })?;
                let base = if leaf {
                    crate::tree::leaf_atlas::LeafAtlas::from_source(source).image
                } else {
                    source
                };
                let tinted = tint_image(&base, color);
                (fit_tile(tinted, MAX_TILE_SIZE), path.to_owned())
            };
            let slot = tiles.len();
            tiles.push(PendingTile {
                key: key.clone(),
                texture,
                species: Vec::new(),
                image,
            });
            index.insert(key, slot);
            slot
        };
        if !tiles[slot].species.contains(&species) {
            tiles[slot].species.push(species);
        }
    }
    report(&format!(
        "Texture atlas: {} {} tile{} from {} tree{}…",
        tiles.len(),
        kind_name(leaf),
        if tiles.len() == 1 { "" } else { "s" },
        trees.len(),
        if trees.len() == 1 { "" } else { "s" }
    ));
    Ok(tiles)
}

fn kind_name(leaf: bool) -> &'static str {
    if leaf { "leaf" } else { "bark" }
}

struct PendingTile {
    key: String,
    texture: String,
    species: Vec<String>,
    image: RgbaImage,
}

fn pack_and_render(
    kind: &str,
    tiles: Vec<PendingTile>,
    options: AtlasOptions,
    report: &mut dyn FnMut(&str),
) -> Result<BakedAtlas, String> {
    let requests: Vec<TileRequest> = tiles
        .iter()
        .map(|tile| TileRequest {
            key: tile.key.clone(),
            width: tile.image.width(),
            height: tile.image.height(),
        })
        .collect();
    let layout = pack_tiles(&requests, options.padding, options.max_size)?;
    let images: Vec<RgbaImage> = tiles.iter().map(|tile| tile.image.clone()).collect();
    let image = render_atlas(&layout, &images)?;
    report(&format!(
        "Texture atlas: {kind} atlas is {}×{} with {} tile{} and {} px padding.",
        layout.width,
        layout.height,
        layout.tiles.len(),
        if layout.tiles.len() == 1 { "" } else { "s" },
        layout.padding
    ));
    let mut baked_tiles = Vec::with_capacity(tiles.len());
    for tile in &tiles {
        let packed = layout
            .tile(&tile.key)
            .ok_or_else(|| format!("The {kind} atlas layout lost tile {}.", tile.key))?;
        baked_tiles.push(BakedTile {
            key: tile.key.clone(),
            texture: tile.texture.clone(),
            species: tile.species.clone(),
            x: packed.x,
            y: packed.y,
            width: packed.width,
            height: packed.height,
            padding: packed.padding,
        });
    }
    Ok(BakedAtlas {
        image,
        layout,
        tiles: baked_tiles,
    })
}

fn bark_tile_for<'a>(
    atlas: &'a Option<BakedAtlas>,
    materials: &Materials,
) -> Option<&'a BakedTile> {
    let atlas = atlas.as_ref()?;
    let key = tile_key(false, materials);
    atlas.tiles.iter().find(|tile| tile.key == key)
}

fn leaf_tile_for<'a>(
    atlas: &'a Option<BakedAtlas>,
    materials: &Materials,
) -> Option<&'a BakedTile> {
    let atlas = atlas.as_ref()?;
    let key = tile_key(true, materials);
    atlas.tiles.iter().find(|tile| tile.key == key)
}

/// A flat colour tile for a species with no texture.
fn flat_tile(color: [f32; 3]) -> RgbaImage {
    let rgb = color.map(|channel| (channel.clamp(0.0, 1.0) * 255.0).round() as u8);
    RgbaImage::from_pixel(
        FLAT_TILE_SIZE,
        FLAT_TILE_SIZE,
        Rgba([rgb[0], rgb[1], rgb[2], 255]),
    )
}

/// Multiply the texture by the straight sRGB material colour, as the shader
/// does in linear light.
fn tint_image(image: &RgbaImage, color: [f32; 3]) -> RgbaImage {
    let linear = color.map(srgb_to_linear);
    let mut out = image.clone();
    for pixel in out.pixels_mut() {
        for channel in 0..3 {
            let value = srgb_to_linear(pixel[channel] as f32 / 255.0) * linear[channel];
            pixel[channel] = (linear_to_srgb(value) * 255.0).round().clamp(0.0, 255.0) as u8;
        }
    }
    out
}

fn linear_to_srgb(value: f32) -> f32 {
    let value = value.clamp(0.0, 1.0);
    if value <= 0.003_130_8 {
        value * 12.92
    } else {
        1.055 * value.powf(1.0 / 2.4) - 0.055
    }
}

/// Scale a tile down so its longest side is at most `max_side`.
fn fit_tile(image: RgbaImage, max_side: u32) -> RgbaImage {
    let longest = image.width().max(image.height());
    if longest <= max_side || longest == 0 {
        return image;
    }
    let scale = max_side as f32 / longest as f32;
    let width = ((image.width() as f32 * scale).round() as u32).max(1);
    let height = ((image.height() as f32 * scale).round() as u32).max(1);
    image::imageops::resize(&image, width, height, image::imageops::FilterType::Lanczos3)
}

/// Wrap a value into 0..1. Non-finite input becomes 0.
pub fn fract(value: f32) -> f32 {
    if !value.is_finite() {
        return 0.0;
    }
    value - value.floor()
}

/// The local 0..1 UV of a bark vertex in its texture, as the mesh shader
/// reads it: tiled, with the free UV area when one is set.
pub fn bark_local_uv(uv: [f32; 2], materials: &Materials) -> [f32; 2] {
    let tiling = if materials.bark_tiling.is_finite() {
        materials.bark_tiling.max(0.01)
    } else {
        1.0
    };
    if let Some(rect) = materials.uv_rect
        && rect[2] > rect[0]
        && rect[3] > rect[1]
    {
        return [
            rect[0] + fract(uv[0] * tiling) * (rect[2] - rect[0]),
            rect[1] + fract(uv[1] * tiling) * (rect[3] - rect[1]),
        ];
    }
    [fract(uv[0] * tiling), fract(uv[1] * tiling)]
}

/// The local 0..1 UV of a leaf vertex in the 2x2 leaf atlas image, as the leaf
/// shader reads it: each card stays in its cell, tiled inside that cell.
pub fn leaf_local_uv(uv: [f32; 2], materials: &Materials) -> [f32; 2] {
    let tiling = if materials.leaf_tiling.is_finite() {
        materials.leaf_tiling.max(0.01)
    } else {
        1.0
    };
    if let Some(rect) = materials.uv_rect
        && rect[2] > rect[0]
        && rect[3] > rect[1]
    {
        return [
            rect[0] + fract(uv[0] * tiling) * (rect[2] - rect[0]),
            rect[1] + fract(uv[1] * tiling) * (rect[3] - rect[1]),
        ];
    }
    let baked = [uv[0] * 2.0, uv[1] * 2.0];
    let local = [fract(baked[0]), fract(baked[1])];
    if let Some(cell) = materials.atlas_cell {
        let column = (cell % 2) as f32;
        let row = ((cell / 2) % 2) as f32;
        return [
            (column + fract(local[0] * tiling)) * 0.5,
            (row + fract(local[1] * tiling)) * 0.5,
        ];
    }
    let column = if baked[0].is_finite() {
        baked[0].floor()
    } else {
        0.0
    };
    let row = if baked[1].is_finite() {
        baked[1].floor().clamp(0.0, 1.0)
    } else {
        0.0
    };
    [
        (column + fract(local[0] * tiling)) * 0.5,
        (row + fract(local[1] * tiling)) * 0.5,
    ]
}

/// Put a local 0..1 UV into the content rectangle of `tile`.
pub fn place_uv(
    local: [f32; 2],
    tile: &AtlasTile,
    atlas_width: u32,
    atlas_height: u32,
) -> [f32; 2] {
    let local_u = if local[0].is_finite() {
        local[0].clamp(0.0, 1.0)
    } else {
        0.0
    };
    let local_v = if local[1].is_finite() {
        local[1].clamp(0.0, 1.0)
    } else {
        0.0
    };
    [
        (tile.x as f32 + local_u * tile.width as f32) / atlas_width.max(1) as f32,
        (tile.y as f32 + local_v * tile.height as f32) / atlas_height.max(1) as f32,
    ]
}

/// Remap one bark UV into the tile content of an atlas.
pub fn remap_bark_uv(
    uv: [f32; 2],
    materials: &Materials,
    tile: &AtlasTile,
    atlas_width: u32,
    atlas_height: u32,
) -> [f32; 2] {
    place_uv(
        bark_local_uv(uv, materials),
        tile,
        atlas_width,
        atlas_height,
    )
}

/// Remap one leaf UV into the tile content of an atlas.
pub fn remap_leaf_uv(
    uv: [f32; 2],
    materials: &Materials,
    tile: &AtlasTile,
    atlas_width: u32,
    atlas_height: u32,
) -> [f32; 2] {
    place_uv(
        leaf_local_uv(uv, materials),
        tile,
        atlas_width,
        atlas_height,
    )
}

fn remap_bark_uvs(
    uvs: &mut [[f32; 2]],
    materials: &Materials,
    tile: &AtlasTile,
    atlas_width: u32,
    atlas_height: u32,
) {
    for uv in uvs {
        *uv = remap_bark_uv(*uv, materials, tile, atlas_width, atlas_height);
    }
}

fn remap_leaf_uvs(
    uvs: &mut [[f32; 2]],
    materials: &Materials,
    tile: &AtlasTile,
    atlas_width: u32,
    atlas_height: u32,
) {
    for uv in uvs {
        *uv = remap_leaf_uv(*uv, materials, tile, atlas_width, atlas_height);
    }
}

fn encode_png(image: &RgbaImage) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    image::DynamicImage::ImageRgba8(image.clone())
        .write_to(&mut Cursor::new(&mut bytes), image::ImageFormat::Png)
        .map_err(|e| format!("Cannot write atlas PNG: {e}"))?;
    Ok(bytes)
}

/// The format of the baked forest model.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AtlasFormat {
    Glb,
    Obj,
}

impl AtlasFormat {
    pub fn parse(text: &str) -> Result<Self, String> {
        match text.trim().to_ascii_lowercase().as_str() {
            "glb" | "gltf" => Ok(Self::Glb),
            "obj" => Ok(Self::Obj),
            other => Err(format!(
                "Unknown atlas export format '{other}'. Use glb or obj."
            )),
        }
    }
}

/// The files one baked forest export wrote.
#[derive(Clone, Debug)]
pub struct BakedFiles {
    pub model: PathBuf,
    pub bark_atlas: Option<PathBuf>,
    pub leaf_atlas: Option<PathBuf>,
    pub manifest: PathBuf,
    pub forest_json: PathBuf,
    /// The total bytes of the model file.
    pub bytes: u64,
    /// The file names written beside the model.
    pub names: Vec<String>,
    /// Baked normal map files written beside the model.
    pub normal_maps: Vec<String>,
}

/// Write a forest that uses the atlases: the model with one material pair,
/// the two atlas images, `atlas.json` and `forest.json`.
pub fn write_baked_forest(
    folder: &Path,
    stem: &str,
    atlas: &ForestAtlas,
    format: AtlasFormat,
) -> Result<BakedFiles, String> {
    fs::create_dir_all(folder).map_err(|e| format!("Cannot create {}: {e}", folder.display()))?;
    let mut names = Vec::new();
    let mut bark_atlas = None;
    if let Some(bark) = &atlas.bark {
        let name = format!("{stem}_bark_atlas.png");
        let path = folder.join(&name);
        bark.save_png(&path)?;
        bark_atlas = Some(path);
        names.push(name);
    }
    let mut leaf_atlas = None;
    if let Some(leaf) = &atlas.leaf {
        let name = format!("{stem}_leaf_atlas.png");
        let path = folder.join(&name);
        leaf.save_png(&path)?;
        leaf_atlas = Some(path);
        names.push(name);
    }
    let bake_report = crate::tree::bake::write_normal_maps(folder, stem, &atlas.materials)?;
    for name in &bake_report.normal_files {
        names.push(name.clone());
    }
    let manifest_path = folder.join("atlas.json");
    fs::write(&manifest_path, atlas_manifest_text(atlas, stem)?)
        .map_err(|e| format!("Cannot write {}: {e}", manifest_path.display()))?;
    names.push("atlas.json".to_owned());

    let bytes = match format {
        AtlasFormat::Glb => {
            let name = format!("{stem}.glb");
            let path = folder.join(&name);
            let bytes = export_baked_forest_glb_named(&path, atlas, stem)?;
            names.push(name);
            bytes
        }
        AtlasFormat::Obj => {
            let name = format!("{stem}.obj");
            let path = folder.join(&name);
            let mtl_name = format!("{stem}.mtl");
            let text = baked_forest_obj_text(atlas, &mtl_name);
            fs::write(&path, &text).map_err(|e| format!("Cannot write {}: {e}", path.display()))?;
            fs::write(folder.join(&mtl_name), baked_mtl_text(atlas, stem))
                .map_err(|e| format!("Cannot write {}: {e}", folder.join(&mtl_name).display()))?;
            names.push(name);
            names.push(mtl_name);
            text.len() as u64
        }
    };
    let model = folder.join(match format {
        AtlasFormat::Glb => format!("{stem}.glb"),
        AtlasFormat::Obj => format!("{stem}.obj"),
    });
    let json_bytes =
        crate::export::forest::export_forest_json_beside_with(&model, &atlas.forest, &atlas.trees)?;
    if json_bytes > 0 {
        names.push("forest.json".to_owned());
    }
    let forest_json = folder.join("forest.json");
    Ok(BakedFiles {
        model,
        bark_atlas,
        leaf_atlas,
        manifest: manifest_path,
        forest_json,
        bytes,
        names,
        normal_maps: bake_report.normal_files,
    })
}

/// The `atlas.json` text: size, padding, and every tile with its species.
pub fn atlas_manifest_text(atlas: &ForestAtlas, stem: &str) -> Result<String, String> {
    let section = |baked: &BakedAtlas, name: String| -> Value {
        json!({
            "image": name,
            "width": baked.width(),
            "height": baked.height(),
            "padding": baked.layout.padding,
            "tile_count": baked.tiles.len(),
            "tiles": baked.tiles.iter().map(|tile| json!({
                "key": tile.key,
                "texture": tile.texture,
                "species": tile.species,
                "x": tile.x,
                "y": tile.y,
                "width": tile.width,
                "height": tile.height,
                "padding": tile.padding,
            })).collect::<Vec<_>>(),
        })
    };
    let snow = atlas.trees.iter().any(|tree| tree.materials.snow > 0.0);
    let bake_settings = atlas.materials.bakes.clamped();
    let normal_maps: Vec<String> = if bake_settings.normal_map {
        let (bark_name, leaf_name) = crate::tree::bake::normal_file_names(stem);
        vec![bark_name, leaf_name]
    } else {
        Vec::new()
    };
    let document = json!({
        "version": 1,
        "units": "pixels; top-left origin; UVs are 0..1 with V down from the image top",
        "padding": atlas.padding(),
        "trees": atlas.trees.len(),
        "remapped_uvs": atlas.remapped_vertices,
        "materials": if snow {
            json!(["bark", "leaves", "snow"])
        } else {
            json!(["bark", "leaves"])
        },
        "bark": atlas.bark.as_ref().map(|baked| section(baked, format!("{stem}_bark_atlas.png"))),
        "leaf": atlas.leaf.as_ref().map(|baked| section(baked, format!("{stem}_leaf_atlas.png"))),
        "bakes": {
            "ao": bake_settings.ao,
            "normalMap": bake_settings.normal_map,
            "resolution": bake_settings.resolution,
            "strength": bake_settings.strength,
            "normal_maps": normal_maps,
        },
    });
    let mut text = serde_json::to_string_pretty(&document)
        .map_err(|e| format!("Cannot write atlas JSON: {e}"))?;
    text.push('\n');
    Ok(text)
}

/// Build the glTF document of a baked forest: one `bark` material, one
/// `leaves` material, and the two atlas images in the same buffer.
pub fn build_baked_forest_gltf(atlas: &ForestAtlas) -> Result<(Value, Vec<u8>), String> {
    build_baked_forest_gltf_named(atlas, "forest")
}

/// Build the glTF document of a baked forest with the normal map file names
/// matching `stem` (the names written next to the export).
pub fn build_baked_forest_gltf_named(
    atlas: &ForestAtlas,
    stem: &str,
) -> Result<(Value, Vec<u8>), String> {
    if atlas.trees.is_empty() {
        return Err("The forest holds no tree, so there is nothing to write.".to_owned());
    }
    let mut bin: Vec<u8> = Vec::new();
    let mut buffer_views: Vec<Value> = Vec::new();
    let mut accessors: Vec<Value> = Vec::new();
    let mut meshes: Vec<Value> = Vec::new();
    let mut nodes: Vec<Value> = Vec::new();
    let snow_material = atlas
        .trees
        .iter()
        .any(|tree| tree.materials.snow > 0.0)
        .then_some(2usize);
    for (index, tree) in atlas.trees.iter().enumerate() {
        let name = tree_name_for(index, &tree.species_name);
        let primitives = tree_primitives(
            &mut bin,
            &mut buffer_views,
            &mut accessors,
            &tree.mesh,
            0,
            tree.materials.snow,
            snow_material,
            false,
        );
        if primitives.is_empty() {
            continue;
        }
        let mesh_index = meshes.len();
        meshes.push(json!({ "name": name, "primitives": primitives }));
        nodes.push(tree_node(tree, &name, mesh_index));
    }
    if meshes.is_empty() {
        return Err("The forest holds no triangle, so there is nothing to write.".to_owned());
    }

    let mut images: Vec<Value> = Vec::new();
    let mut textures: Vec<Value> = Vec::new();
    let mut samplers: Vec<Value> = Vec::new();
    let mut add_texture = |baked: &BakedAtlas, name: &str| -> Result<usize, String> {
        let bytes = baked.png_bytes()?;
        let view = add_view(&mut bin, &mut buffer_views, &bytes, None);
        images.push(json!({
            "bufferView": view,
            "mimeType": "image/png",
            "name": name,
        }));
        // Clamp to edge: the tile padding carries the edge pixels, so a mip
        // never reads the next tile.
        samplers.push(json!({
            "name": name,
            "magFilter": 9729,
            "minFilter": 9987,
            "wrapS": 33071,
            "wrapT": 33071,
        }));
        textures.push(json!({
            "name": name,
            "sampler": samplers.len() - 1,
            "source": images.len() - 1,
        }));
        Ok(textures.len() - 1)
    };
    let bark_texture = match &atlas.bark {
        Some(baked) => Some(add_texture(baked, "forest_bark_atlas")?),
        None => None,
    };
    let leaf_texture = match &atlas.leaf {
        Some(baked) => Some(add_texture(baked, "forest_leaf_atlas")?),
        None => None,
    };
    let mut normal_textures: [Option<usize>; 2] = [None, None];
    if atlas.materials.bakes.clamped().normal_map {
        let (bark_name, leaf_name) = crate::tree::bake::normal_file_names(stem);
        for (slot, name) in [bark_name, leaf_name].into_iter().enumerate() {
            images.push(json!({ "uri": name, "name": name }));
            samplers.push(json!({
                "name": name,
                "magFilter": 9729,
                "minFilter": 9987,
                "wrapS": 10497,
                "wrapT": 10497,
            }));
            textures.push(json!({
                "name": name,
                "sampler": samplers.len() - 1,
                "source": images.len() - 1,
            }));
            normal_textures[slot] = Some(textures.len() - 1);
        }
    }

    let mut bark_pbr = json!({
        "baseColorFactor": [1.0, 1.0, 1.0, 1.0],
        "metallicFactor": 0.0,
        "roughnessFactor": 0.9,
    });
    if let Some(index) = bark_texture {
        bark_pbr["baseColorTexture"] = json!({ "index": index });
    }
    let mut leaf_pbr = json!({
        "baseColorFactor": [1.0, 1.0, 1.0, 1.0],
        "metallicFactor": 0.0,
        "roughnessFactor": 0.75,
    });
    if let Some(index) = leaf_texture {
        leaf_pbr["baseColorTexture"] = json!({ "index": index });
    }

    let roots: Vec<usize> = (0..nodes.len()).collect();
    let mut bark_material = json!({
        "name": "bark",
        "pbrMetallicRoughness": bark_pbr,
        "doubleSided": false,
    });
    let mut leaf_material = json!({
        "name": "leaves",
        "pbrMetallicRoughness": leaf_pbr,
        "doubleSided": true,
        "alphaMode": "MASK",
        "alphaCutoff": 0.5,
    });
    let normal_scale = atlas.materials.bakes.clamped().strength;
    if let Some(index) = normal_textures[0] {
        bark_material["normalTexture"] = json!({ "index": index, "scale": normal_scale });
    }
    if let Some(index) = normal_textures[1] {
        leaf_material["normalTexture"] = json!({ "index": index, "scale": normal_scale });
    }
    let mut baked_materials = vec![bark_material, leaf_material];
    if snow_material.is_some() {
        baked_materials.push(crate::export::snow::snow_material_json());
    }
    let mut document = json!({
        "asset": {
            "version": "2.0",
            "generator": concat!("Grove ", env!("CARGO_PKG_VERSION")),
        },
        "scene": 0,
        "scenes": [{ "nodes": roots }],
        "nodes": nodes,
        "meshes": meshes,
        "materials": baked_materials,
        "accessors": accessors,
        "bufferViews": buffer_views,
        "buffers": [{ "byteLength": bin.len() }],
    });
    if !images.is_empty() {
        document["images"] = json!(images);
        document["textures"] = json!(textures);
        document["samplers"] = json!(samplers);
    }
    Ok((document, bin))
}

/// Write the baked forest as one `.glb`. Returns the bytes written.
pub fn export_baked_forest_glb(path: &Path, atlas: &ForestAtlas) -> Result<u64, String> {
    export_baked_forest_glb_named(path, atlas, "forest")
}

/// Write the baked forest as one `.glb` with normal map file names matching
/// `stem`. Returns the bytes written.
pub fn export_baked_forest_glb_named(
    path: &Path,
    atlas: &ForestAtlas,
    stem: &str,
) -> Result<u64, String> {
    let (document, bin) = build_baked_forest_gltf_named(atlas, stem)?;
    let bytes = to_glb(&document, &bin)?;
    fs::write(path, &bytes).map_err(|e| format!("Cannot write {}: {e}", path.display()))?;
    Ok(bytes.len() as u64)
}

/// The OBJ text of a baked forest: one object per tree, two materials.
pub fn baked_forest_obj_text(atlas: &ForestAtlas, mtl_name: &str) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "# Grove baked forest export");
    let _ = writeln!(out, "# units: meters, Y up, one object per tree, atlas UVs");
    let _ = writeln!(out, "mtllib {mtl_name}");
    let mut vertex_offset = 0u32;
    let mut world = crate::mesh::TreeMesh::default();
    for (index, tree) in atlas.trees.iter().enumerate() {
        crate::tree::forest::compose(
            std::slice::from_ref(tree),
            std::slice::from_ref(&tree.mesh),
            &mut world,
        );
        if world.bark.is_empty() && world.leaves.is_empty() {
            continue;
        }
        let _ = writeln!(out, "o {}", tree_name_for(index, &tree.species_name));
        let snow = tree.materials.snow;
        vertex_offset = write_obj_part(&mut out, "bark", &world.bark, vertex_offset, snow);
        vertex_offset = write_obj_part(&mut out, "leaves", &world.leaves, vertex_offset, snow);
    }
    out
}

fn write_obj_part(
    out: &mut String,
    material: &str,
    data: &crate::mesh::MeshData,
    offset: u32,
    snow: f32,
) -> u32 {
    if data.is_empty() {
        return offset;
    }
    for p in &data.positions {
        let _ = writeln!(out, "v {:.6} {:.6} {:.6}", p[0], p[1], p[2]);
    }
    for uv in &data.uvs {
        let _ = writeln!(out, "vt {:.6} {:.6}", uv[0], 1.0 - uv[1]);
    }
    for n in &data.normals {
        let _ = writeln!(out, "vn {:.6} {:.6} {:.6}", n[0], n[1], n[2]);
    }
    let _ = writeln!(out, "usemtl {material}");
    let _ = writeln!(out, "s 1");
    let mut current = material;
    for tri in data.indices.chunks_exact(3) {
        let next = if crate::export::snow::triangle_snowy(data, tri, snow) {
            "Snow"
        } else {
            material
        };
        if next != current {
            let _ = writeln!(out, "usemtl {next}");
            current = next;
        }
        let a = tri[0] + offset + 1;
        let b = tri[1] + offset + 1;
        let c = tri[2] + offset + 1;
        let _ = writeln!(out, "f {a}/{a}/{a} {b}/{b}/{b} {c}/{c}/{c}");
    }
    offset + data.vertex_count() as u32
}

fn baked_mtl_text(atlas: &ForestAtlas, stem: &str) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "# Grove atlas material library");
    let _ = writeln!(out, "newmtl bark");
    let _ = writeln!(out, "Kd 1.00000 1.00000 1.00000");
    let _ = writeln!(out, "Ka 0.0 0.0 0.0");
    let _ = writeln!(out, "Ks 0.05 0.05 0.05");
    let _ = writeln!(out, "Ns 16.0");
    let _ = writeln!(out, "d 1.0");
    let _ = writeln!(out, "illum 2");
    if atlas.bark.is_some() {
        let _ = writeln!(out, "map_Kd {stem}_bark_atlas.png");
    }
    if atlas.materials.bakes.clamped().normal_map {
        let (bark_name, _) = crate::tree::bake::normal_file_names(stem);
        let _ = writeln!(out, "norm {bark_name}");
        let _ = writeln!(out, "# grove_normal_map {bark_name}");
    }
    let _ = writeln!(out, "newmtl leaves");
    let _ = writeln!(out, "Kd 1.00000 1.00000 1.00000");
    let _ = writeln!(out, "Ka 0.0 0.0 0.0");
    let _ = writeln!(out, "Ks 0.05 0.05 0.05");
    let _ = writeln!(out, "Ns 16.0");
    let _ = writeln!(out, "d 1.0");
    let _ = writeln!(out, "illum 2");
    if atlas.leaf.is_some() {
        let _ = writeln!(out, "map_Kd {stem}_leaf_atlas.png");
        let _ = writeln!(out, "map_d {stem}_leaf_atlas.png");
    }
    if atlas.materials.bakes.clamped().normal_map {
        let (_, leaf_name) = crate::tree::bake::normal_file_names(stem);
        let _ = writeln!(out, "norm {leaf_name}");
        let _ = writeln!(out, "# grove_normal_map {leaf_name}");
    }
    if atlas.trees.iter().any(|tree| tree.materials.snow > 0.0) {
        let colour = crate::export::snow::snow_srgb();
        let _ = writeln!(out, "newmtl Snow");
        let _ = writeln!(out, "Kd {:.5} {:.5} {:.5}", colour[0], colour[1], colour[2]);
        let _ = writeln!(out, "Ka 0.0 0.0 0.0");
        let _ = writeln!(out, "Ks 0.05 0.05 0.05");
        let _ = writeln!(out, "Ns 16.0");
        let _ = writeln!(out, "d 1.0");
        let _ = writeln!(out, "illum 2");
    }
    out
}

/// Everything a background atlas bake needs.
#[derive(Clone)]
pub struct AtlasInput {
    pub folder: PathBuf,
    pub stem: String,
    pub params: TreeParams,
    pub materials: Materials,
    pub forest: ForestParams,
    pub variation: ForestVariation,
    pub growth: f32,
    /// The LOD level every tree is written at.
    pub level: usize,
    pub options: AtlasOptions,
    pub format: AtlasFormat,
}

/// The result of one bake, ready for the app's atlas window.
#[derive(Clone, Debug)]
pub struct AtlasView {
    pub bark: Option<RgbaImage>,
    pub leaf: Option<RgbaImage>,
    pub bark_tiles: usize,
    pub leaf_tiles: usize,
    pub bark_size: [u32; 2],
    pub leaf_size: [u32; 2],
    pub padding: u32,
    pub trees: usize,
    pub remapped_vertices: usize,
    pub folder: String,
    pub model: String,
    pub files: Vec<String>,
    pub summary: String,
}

/// Run one bake: build the forest, bake both atlases, write the files.
pub fn run_atlas_bake(
    input: &AtlasInput,
    report: &mut dyn FnMut(&str),
) -> Result<(ForestAtlas, BakedFiles), String> {
    let count = input.forest.clamped().resolved_count();
    report(&format!(
        "Texture atlas: building {count} trees at LOD{}…",
        input.level
    ));
    let scene = ForestScene::build_export_at_with_variation_and_materials(
        &input.params,
        &input.materials,
        &input.forest,
        &input.variation,
        input.growth,
        input.level,
    );
    let mut atlas = bake_forest_atlas_with(&scene.trees, input.options, report)?;
    atlas.forest = input.forest.clamped();
    report(&format!(
        "Texture atlas: writing {} and the atlas images to {}…",
        input.stem,
        input.folder.display()
    ));
    let files = write_baked_forest(&input.folder, &input.stem, &atlas, input.format)?;
    Ok((atlas, files))
}

/// Build the window view from a finished bake.
pub fn view_from(atlas: &ForestAtlas, files: &BakedFiles) -> AtlasView {
    AtlasView {
        bark: atlas.bark.as_ref().map(|baked| baked.image.clone()),
        leaf: atlas.leaf.as_ref().map(|baked| baked.image.clone()),
        bark_tiles: atlas.bark_tiles(),
        leaf_tiles: atlas.leaf_tiles(),
        bark_size: atlas
            .bark
            .as_ref()
            .map(|baked| [baked.width(), baked.height()])
            .unwrap_or([0, 0]),
        leaf_size: atlas
            .leaf
            .as_ref()
            .map(|baked| [baked.width(), baked.height()])
            .unwrap_or([0, 0]),
        padding: atlas.padding(),
        trees: atlas.trees.len(),
        remapped_vertices: atlas.remapped_vertices,
        folder: files
            .model
            .parent()
            .map(|parent| parent.display().to_string())
            .unwrap_or_default(),
        model: files.model.display().to_string(),
        files: files.names.clone(),
        summary: format!("{} Wrote {}.", atlas.summary(), files.names.join(", ")),
    }
}

/// One message from the atlas worker.
pub enum AtlasEvent {
    Progress(String),
    Done(Box<AtlasView>),
    Failed(String),
}

/// A running atlas bake on a worker thread.
pub struct AtlasJob {
    pub rx: Receiver<AtlasEvent>,
    pub running: Arc<AtomicBool>,
}

/// Start one bake on a worker thread, so the window keeps drawing.
pub fn start_atlas_job(input: AtlasInput) -> AtlasJob {
    let (tx, rx) = channel();
    let running = Arc::new(AtomicBool::new(true));
    let flag = running.clone();
    std::thread::spawn(move || {
        let mut report = |line: &str| {
            let _ = tx.send(AtlasEvent::Progress(line.to_owned()));
        };
        match run_atlas_bake(&input, &mut report) {
            Ok((atlas, files)) => {
                let view = view_from(&atlas, &files);
                let _ = tx.send(AtlasEvent::Done(Box::new(view)));
            }
            Err(error) => {
                let _ = tx.send(AtlasEvent::Failed(error));
            }
        }
        flag.store(false, Ordering::SeqCst);
    });
    AtlasJob { rx, running }
}
