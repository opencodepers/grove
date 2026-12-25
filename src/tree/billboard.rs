//! Baked billboard for the last level of detail.
//!
//! The full tree is rendered once, from the front, with a software renderer.
//! The result is a texture with an alpha mask. Two quads cross at right angles
//! and share that texture. The quads cover the LOD0 bounds exactly, so the
//! billboard has the same height and width as the tree it replaces.
//!
//! The bake needs no GPU and no window. Leaf cards take their alpha from the
//! leaf texture when one is set, so the silhouette follows the leaves. Colour
//! is bled into the transparent pixels, so a filtered or mipmapped texture has
//! no dark fringe around the leaves.

use crate::mesh::{Bounds, MeshData, TreeMesh};
use crate::model::Materials;
use glam::{Vec2, Vec3};
use image::{Rgba, RgbaImage};

/// Height of the baked texture in pixels. The width follows the tree shape.
pub const TEXTURE_HEIGHT: u32 = 512;
/// Alpha above this value stays in the baked image.
const ALPHA_CUTOFF: u8 = 128;
/// How many pixels of colour are copied into the transparent border.
const BLEED_PIXELS: usize = 4;

/// A baked billboard: two crossed quads plus the texture they share.
#[derive(Clone, Debug)]
pub struct Billboard {
    /// The quads. `bark` is empty; both quads live in `leaves`.
    pub mesh: TreeMesh,
    /// Baked image with alpha. Row 0 is the top of the tree.
    pub texture: RgbaImage,
}

impl Billboard {
    pub fn triangle_count(&self) -> usize {
        self.mesh.triangle_count()
    }

    pub fn bounds(&self) -> Bounds {
        self.mesh.bounds
    }

    pub fn texture_size(&self) -> (u32, u32) {
        self.texture.dimensions()
    }
}

/// Render `tree` from the front and build the two crossed quads.
///
/// `tree` should be LOD0. The quads take their size from its bounds, so the
/// billboard matches the full tree in height and crown width.
pub fn bake(tree: &TreeMesh, materials: &Materials) -> Result<Billboard, String> {
    bake_with(tree, materials, 2)
}

/// The same, with `planes` quads (1 to 3) spread evenly round the trunk.
pub fn bake_with(tree: &TreeMesh, materials: &Materials, planes: u32) -> Result<Billboard, String> {
    let bounds = tree.bounds;
    if !bounds.is_valid() {
        return Err("The tree has no bounds, so it cannot be baked.".to_owned());
    }
    let size = bounds.size().max(Vec3::splat(0.001));
    let height = size.y;
    let width = size.x;

    let texture_height = TEXTURE_HEIGHT;
    let texture_width = ((texture_height as f32 * width / height).round() as u32).clamp(32, 1024);
    let leaf_texture = load_leaf_texture(materials)?;

    let mut texture = RgbaImage::from_pixel(texture_width, texture_height, Rgba([0, 0, 0, 0]));

    // Orthographic front view, looking along -Z. Screen y runs down, so the
    // top of the tree is row 0.
    let light = Vec3::new(0.45, 0.82, 0.36).normalize();
    let to_pixel = |p: Vec3| {
        Vec2::new(
            (p.x - bounds.min.x) / width * (texture_width.saturating_sub(1)) as f32,
            (bounds.max.y - p.y) / height * (texture_height.saturating_sub(1)) as f32,
        )
    };

    let mut depth = vec![f32::NEG_INFINITY; (texture_width * texture_height) as usize];

    for (data, color, leaf) in [
        (&tree.bark, materials.bark_color, false),
        (&tree.leaves, materials.leaf_color, true),
    ] {
        for triangle in data.indices.chunks_exact(3) {
            let mut points = [Vec2::ZERO; 3];
            let mut uvs = [Vec2::ZERO; 3];
            let mut depths = [0.0f32; 3];
            let mut visible = true;
            for slot in 0..3 {
                let index = triangle[slot] as usize;
                let Some(position) = data.positions.get(index) else {
                    visible = false;
                    break;
                };
                let position = Vec3::from_array(*position);
                points[slot] = to_pixel(position);
                uvs[slot] = data
                    .uvs
                    .get(index)
                    .map(|uv| Vec2::from_array(*uv))
                    .unwrap_or(Vec2::ZERO);
                depths[slot] = position.z;
            }
            if !visible {
                continue;
            }

            let normal = triangle_normal(&data.positions, triangle);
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
                .min(texture_width as i32 - 1);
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
                .min(texture_height as i32 - 1);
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
                    let slot = y as usize * texture_width as usize + x as usize;
                    if z <= depth[slot] {
                        continue;
                    }

                    let mut rgb = color;
                    if leaf {
                        let uv = uvs[0] * w0 + uvs[1] * w1 + uvs[2] * w2;
                        if let Some(texture) = &leaf_texture {
                            let texel = sample(texture, uv);
                            if texel[3] < ALPHA_CUTOFF {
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
                    let pixel = [
                        (rgb[0] * shade * 255.0).clamp(0.0, 255.0) as u8,
                        (rgb[1] * shade * 255.0).clamp(0.0, 255.0) as u8,
                        (rgb[2] * shade * 255.0).clamp(0.0, 255.0) as u8,
                        255,
                    ];
                    texture.put_pixel(x as u32, y as u32, Rgba(pixel));
                }
            }
        }
    }

    bleed_colour(&mut texture);
    let mesh = crossed_quads(&bounds, planes.clamp(1, 3));
    Ok(Billboard { mesh, texture })
}

/// Two flat quads, crossed at right angles, that cover `bounds`.
fn crossed_quads(bounds: &Bounds, planes: u32) -> TreeMesh {
    let center = bounds.center();
    let mut leaves = MeshData::default();
    if planes != 2 {
        // One plane faces the front; three add a pair at 60 degrees.
        let step = std::f32::consts::PI / planes.max(1) as f32;
        for index in 0..planes.max(1) {
            let angle = index as f32 * step;
            let (sin, cos) = angle.sin_cos();
            let half = (bounds.max.x - bounds.min.x).max(0.001) * 0.5;
            let normal = Vec3::new(sin, 0.0, cos);
            let side = Vec3::new(cos, 0.0, -sin) * half;
            push_quad(
                &mut leaves,
                [
                    center - side + Vec3::Y * (bounds.min.y - center.y),
                    center + side + Vec3::Y * (bounds.min.y - center.y),
                    center + side + Vec3::Y * (bounds.max.y - center.y),
                    center - side + Vec3::Y * (bounds.max.y - center.y),
                ],
                normal,
                bounds,
            );
        }
        let bounds = Bounds::from_meshes(&[&leaves]);
        return TreeMesh {
            bark: MeshData::default(),
            leaves,
            bounds,
            skeleton: Default::default(),
        };
    }
    // Quad 1 lies in the X-Y plane at the center depth and faces +Z.
    push_quad(
        &mut leaves,
        [
            Vec3::new(bounds.min.x, bounds.min.y, center.z),
            Vec3::new(bounds.max.x, bounds.min.y, center.z),
            Vec3::new(bounds.max.x, bounds.max.y, center.z),
            Vec3::new(bounds.min.x, bounds.max.y, center.z),
        ],
        Vec3::Z,
        bounds,
    );
    // Quad 2 lies in the Z-Y plane at the center width and faces +X.
    push_quad(
        &mut leaves,
        [
            Vec3::new(center.x, bounds.min.y, bounds.max.z),
            Vec3::new(center.x, bounds.min.y, bounds.min.z),
            Vec3::new(center.x, bounds.max.y, bounds.min.z),
            Vec3::new(center.x, bounds.max.y, bounds.max.z),
        ],
        Vec3::X,
        bounds,
    );
    let bounds = Bounds::from_meshes(&[&leaves]);
    TreeMesh {
        bark: MeshData::default(),
        leaves,
        bounds,
        skeleton: Default::default(),
    }
}

/// One quad with UVs running from the top left, matching the baked image.
///
/// The quads sway as one card that hangs from the ground under the trunk: the
/// bottom corners stay put and the top corners lean most. The channels use the
/// same layout as the tree meshes.
fn push_quad(data: &mut MeshData, corners: [Vec3; 4], normal: Vec3, bounds: &Bounds) {
    let base = data.positions.len() as u32;
    let pivot = Vec3::new(bounds.center().x, bounds.min.y, bounds.center().z);
    let height = (bounds.max.y - bounds.min.y).max(1e-4);
    // Corners run from the bottom left. Row 0 of the baked image is the top of
    // the tree, so the bottom corners have v = 1 and the top corners v = 0.
    let uvs = [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]];
    for (position, uv) in corners.iter().zip(uvs) {
        let up = ((position.y - bounds.min.y) / height).clamp(0.0, 1.0);
        data.positions.push(position.to_array());
        data.normals.push(normal.to_array());
        data.uvs.push(uv);
        data.sway.push(up);
        data.phase.push(0.0);
        data.pivots.push(pivot.to_array());
        data.trunk.push(up);
    }
    data.indices
        .extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
}

fn triangle_normal(positions: &[[f32; 3]], triangle: &[u32]) -> Vec3 {
    let point = |slot: u32| {
        positions
            .get(slot as usize)
            .map(|p| Vec3::from_array(*p))
            .unwrap_or(Vec3::ZERO)
    };
    let a = point(triangle[0]);
    let b = point(triangle[1]);
    let c = point(triangle[2]);
    (b - a).cross(c - a).normalize_or_zero()
}

fn load_leaf_texture(materials: &Materials) -> Result<Option<RgbaImage>, String> {
    let path = materials.leaf_texture.trim();
    if path.is_empty() {
        return Ok(None);
    }
    let image = crate::assets::read_rgba(path)
        .map_err(|e| format!("Cannot read leaf texture {path} for the billboard: {e}"))?;
    Ok(Some(image))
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

/// Copy the colour of opaque pixels into the transparent border. A texture
/// filter then blends leaf colour with leaf colour, not with black.
fn bleed_colour(texture: &mut RgbaImage) {
    let (width, height) = texture.dimensions();
    for _ in 0..BLEED_PIXELS {
        let source = texture.clone();
        let mut changed = false;
        for y in 0..height as i32 {
            for x in 0..width as i32 {
                let pixel = source.get_pixel(x as u32, y as u32).0;
                if pixel[3] != 0 {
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
                    let neighbour = source.get_pixel(nx as u32, ny as u32).0;
                    if neighbour[3] == 0 {
                        continue;
                    }
                    for channel in 0..3 {
                        sum[channel] += neighbour[channel] as u32;
                    }
                    count += 1;
                }
                if count == 0 {
                    continue;
                }
                let colour = [
                    (sum[0] / count) as u8,
                    (sum[1] / count) as u8,
                    (sum[2] / count) as u8,
                ];
                texture.put_pixel(
                    x as u32,
                    y as u32,
                    Rgba([colour[0], colour[1], colour[2], 0]),
                );
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
}
