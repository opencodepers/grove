//! Software billboard atlas: four views of a tree in a 2x2 PNG grid.
//!
//! The views are 0, 90, 180 and 270 degrees around Y. Every cell uses the same
//! framing, so the plane size is the same for all directions. Colour is bled
//! into the transparent border of each cell, so a filtered image has no dark
//! fringe around the leaves. The bake needs no GPU and no window.

use crate::mesh::TreeMesh;
use crate::model::Materials;
use glam::{Vec2, Vec3};
use image::{Rgba, RgbaImage};

/// The atlas is a 2x2 grid of views.
pub const ATLAS_COLUMNS: u32 = 2;
pub const ATLAS_ROWS: u32 = 2;
/// Views in the atlas: front, right, back and left.
pub const ATLAS_VIEWS: u32 = ATLAS_COLUMNS * ATLAS_ROWS;
/// Height of one view cell in pixels. The width follows the tree shape.
pub const CELL_HEIGHT: u32 = 512;
/// How many pixels of colour are copied into the transparent border.
const BLEED_PIXELS: usize = 3;

/// A baked billboard atlas and the world size one view covers.
#[derive(Clone, Debug)]
pub struct ImpostorAtlas {
    /// The 2x2 image. Cell 0 (top left) is the front view.
    pub image: RgbaImage,
    /// Size of one view cell in pixels.
    pub cell_pixels: (u32, u32),
    /// Views in the image.
    pub views: u32,
    /// World width one view covers, in metres.
    pub world_width: f32,
    /// World height one view covers, in metres.
    pub world_height: f32,
}

impl ImpostorAtlas {
    /// The corner UVs of one view: u0, v0, u1, v1 in the whole atlas.
    /// V runs down from the top of the image, as the tree UVs do.
    pub fn view_uv(&self, view: usize) -> [f32; 4] {
        let views = self.views.max(1) as usize;
        let index = view % views;
        let column = index as u32 % ATLAS_COLUMNS;
        let row = index as u32 / ATLAS_COLUMNS;
        let du = 1.0 / ATLAS_COLUMNS as f32;
        let dv = 1.0 / ATLAS_ROWS as f32;
        [
            column as f32 * du,
            row as f32 * dv,
            (column + 1) as f32 * du,
            (row + 1) as f32 * dv,
        ]
    }

    /// The front view cell, used by the exported billboard plane.
    pub fn front_uv(&self) -> [f32; 4] {
        self.view_uv(0)
    }
}

/// Bake four views of `tree` into a 2x2 atlas.
pub fn bake(tree: &TreeMesh, materials: &Materials) -> Result<ImpostorAtlas, String> {
    let bounds = tree.bounds;
    if !bounds.is_valid() {
        return Err("The tree has no bounds, so the billboard cannot be baked.".to_owned());
    }
    let size = bounds.size().max(Vec3::splat(0.001));
    let world_width = size.x.max(size.z).max(0.001);
    let world_height = size.y.max(0.001);
    let cell_height = CELL_HEIGHT;
    let cell_width =
        ((cell_height as f32 * world_width / world_height).round() as u32).clamp(32, CELL_HEIGHT);
    let leaf_texture = load_leaf_texture(materials)?;

    let mut atlas = RgbaImage::from_pixel(
        cell_width * ATLAS_COLUMNS,
        cell_height * ATLAS_ROWS,
        Rgba([0, 0, 0, 0]),
    );
    for view in 0..ATLAS_VIEWS as usize {
        let yaw = view as f32 * 360.0 / ATLAS_VIEWS as f32;
        let cell = render_view(
            tree,
            materials,
            leaf_texture.as_ref(),
            &bounds,
            world_width,
            world_height,
            cell_width,
            cell_height,
            yaw,
        );
        let column = view as u32 % ATLAS_COLUMNS;
        let row = view as u32 / ATLAS_COLUMNS;
        for y in 0..cell_height {
            for x in 0..cell_width {
                let pixel = *cell.get_pixel(x, y);
                atlas.put_pixel(column * cell_width + x, row * cell_height + y, pixel);
            }
        }
    }
    Ok(ImpostorAtlas {
        image: atlas,
        cell_pixels: (cell_width, cell_height),
        views: ATLAS_VIEWS,
        world_width,
        world_height,
    })
}

#[allow(clippy::too_many_arguments)]
fn render_view(
    tree: &TreeMesh,
    materials: &Materials,
    leaf_texture: Option<&RgbaImage>,
    bounds: &crate::mesh::Bounds,
    world_width: f32,
    world_height: f32,
    width: u32,
    height: u32,
    yaw: f32,
) -> RgbaImage {
    let center = bounds.center();
    let half_width = world_width * 0.5;
    let top = bounds.max.y;
    let (sin, cos) = yaw.to_radians().sin_cos();
    let turn = |p: Vec3| {
        let dx = p.x - center.x;
        let dz = p.z - center.z;
        Vec3::new(dx * cos + dz * sin, p.y, -dx * sin + dz * cos)
    };
    let to_pixel = |p: Vec3| {
        Vec2::new(
            (p.x + half_width) / world_width * (width.saturating_sub(1)) as f32,
            (top - p.y) / world_height * (height.saturating_sub(1)) as f32,
        )
    };

    let mut texture = RgbaImage::from_pixel(width, height, Rgba([0, 0, 0, 0]));
    let mut depth = vec![f32::NEG_INFINITY; (width * height) as usize];
    let light = Vec3::new(0.45, 0.82, 0.36).normalize();
    let cutoff = (materials.cutout.clamp(0.05, 0.95) * 255.0).round() as u8;
    let parts = [
        (&tree.bark, materials.bark_color, false),
        (&tree.leaves, materials.leaf_color, true),
    ];

    for (data, color, leaf) in parts {
        for triangle in data.indices.chunks_exact(3) {
            let mut points = [Vec2::ZERO; 3];
            let mut uvs = [Vec2::ZERO; 3];
            let mut depths = [0.0f32; 3];
            let mut rotated = [Vec3::ZERO; 3];
            let mut visible = true;
            for slot in 0..3 {
                let index = triangle[slot] as usize;
                let Some(position) = data.positions.get(index) else {
                    visible = false;
                    break;
                };
                let point = turn(Vec3::from_array(*position));
                rotated[slot] = point;
                points[slot] = to_pixel(point);
                depths[slot] = point.z;
                uvs[slot] = data
                    .uvs
                    .get(index)
                    .map(|uv| Vec2::from_array(*uv))
                    .unwrap_or(Vec2::ZERO);
            }
            if !visible {
                continue;
            }
            let normal = (rotated[1] - rotated[0])
                .cross(rotated[2] - rotated[0])
                .normalize_or_zero();
            let shade = 0.45 + 0.55 * normal.dot(light).abs();
            let min_x = points
                .iter()
                .map(|p| p.x)
                .fold(f32::INFINITY, f32::min)
                .floor()
                .max(0.0) as i32;
            let max_x = (points
                .iter()
                .map(|p| p.x)
                .fold(f32::NEG_INFINITY, f32::max)
                .ceil() as i32)
                .min(width as i32 - 1);
            let min_y = points
                .iter()
                .map(|p| p.y)
                .fold(f32::INFINITY, f32::min)
                .floor()
                .max(0.0) as i32;
            let max_y = (points
                .iter()
                .map(|p| p.y)
                .fold(f32::NEG_INFINITY, f32::max)
                .ceil() as i32)
                .min(height as i32 - 1);
            if min_x > max_x || min_y > max_y {
                continue;
            }

            let [pa, pb, pc] = points;
            let denominator = (pb.y - pc.y) * (pa.x - pc.x) + (pc.x - pb.x) * (pa.y - pc.y);
            if denominator.abs() < 1e-9 {
                continue;
            }
            for y in min_y..=max_y {
                for x in min_x..=max_x {
                    let px = x as f32 + 0.5;
                    let py = y as f32 + 0.5;
                    let w0 =
                        ((pb.y - pc.y) * (px - pc.x) + (pc.x - pb.x) * (py - pc.y)) / denominator;
                    let w1 =
                        ((pc.y - pa.y) * (px - pc.x) + (pa.x - pc.x) * (py - pc.y)) / denominator;
                    let w2 = 1.0 - w0 - w1;
                    if w0 < 0.0 || w1 < 0.0 || w2 < 0.0 {
                        continue;
                    }
                    let z = w0 * depths[0] + w1 * depths[1] + w2 * depths[2];
                    let slot = y as usize * width as usize + x as usize;
                    if z <= depth[slot] {
                        continue;
                    }
                    let mut rgb = color;
                    if leaf {
                        if let Some(texture) = leaf_texture {
                            let uv = uvs[0] * w0 + uvs[1] * w1 + uvs[2] * w2;
                            let texel = sample(texture, uv);
                            if texel[3] < cutoff {
                                continue;
                            }
                            rgb = [
                                color[0] * srgb(texel[0]),
                                color[1] * srgb(texel[1]),
                                color[2] * srgb(texel[2]),
                            ];
                        }
                    }
                    depth[slot] = z;
                    texture.put_pixel(
                        x as u32,
                        y as u32,
                        Rgba([
                            (rgb[0] * shade * 255.0).clamp(0.0, 255.0) as u8,
                            (rgb[1] * shade * 255.0).clamp(0.0, 255.0) as u8,
                            (rgb[2] * shade * 255.0).clamp(0.0, 255.0) as u8,
                            255,
                        ]),
                    );
                }
            }
        }
    }
    bleed_colour(&mut texture);
    texture
}

fn load_leaf_texture(materials: &Materials) -> Result<Option<RgbaImage>, String> {
    let path = materials.leaf_texture.trim();
    if path.is_empty() {
        return Ok(None);
    }
    // The leaf cards sample their own cell of the 2x2 atlas, so the billboard
    // bakes with the same atlas image.
    let atlas = crate::tree::leaf_atlas::LeafAtlas::from_path(path)
        .map_err(|e| format!("Cannot read leaf texture {path} for the billboard: {e}"))?;
    Ok(Some(atlas.image))
}

fn sample(texture: &RgbaImage, uv: Vec2) -> [u8; 4] {
    let (width, height) = texture.dimensions();
    let u = uv.x.rem_euclid(1.0);
    let v = uv.y.rem_euclid(1.0);
    let x = ((u * width as f32) as u32).min(width - 1);
    let y = ((v * height as f32) as u32).min(height - 1);
    texture.get_pixel(x, y).0
}

fn srgb(value: u8) -> f32 {
    value as f32 / 255.0
}

/// Copy the colour of opaque pixels into the transparent border, so a filtered
/// image blends leaf colour with leaf colour, not with black.
fn bleed_colour(texture: &mut RgbaImage) {
    let (width, height) = texture.dimensions();
    for _ in 0..BLEED_PIXELS {
        let source = texture.clone();
        for y in 0..height as i32 {
            for x in 0..width as i32 {
                if source.get_pixel(x as u32, y as u32).0[3] != 0 {
                    continue;
                }
                let mut sum = [0u32; 3];
                let mut count = 0u32;
                for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    let nx = x + dx;
                    let ny = y + dy;
                    if nx < 0 || ny < 0 || nx >= width as i32 || ny >= height as i32 {
                        continue;
                    }
                    let pixel = source.get_pixel(nx as u32, ny as u32).0;
                    if pixel[3] != 0 {
                        sum[0] += pixel[0] as u32;
                        sum[1] += pixel[1] as u32;
                        sum[2] += pixel[2] as u32;
                        count += 1;
                    }
                }
                if let (Some(r), Some(g), Some(b)) = (
                    sum[0].checked_div(count),
                    sum[1].checked_div(count),
                    sum[2].checked_div(count),
                ) {
                    texture.put_pixel(x as u32, y as u32, Rgba([r as u8, g as u8, b as u8, 0]));
                }
            }
        }
    }
}
