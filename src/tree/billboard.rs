//! Baked billboard for the last level of detail.
//!
//! The full tree is rendered with a software renderer into a texture with an
//! alpha mask. The default is one front view, used by two crossed quads.
//! Four or eight views are packed into one atlas in a clear row-major grid,
//! with the camera azimuth of every cell in the metadata. Two crossed quads
//! still carry the billboard; an engine script picks the atlas cell nearest
//! its camera.
//!
//! The quads cover the LOD0 bounds, so the billboard has the same height and
//! width as the tree it replaces. The bake needs no GPU and no window. Leaf
//! cards take their alpha from the leaf texture when one is set. Colour is
//! bled into the transparent pixels of each cell, so a filtered or mipmapped
//! texture has no dark fringe around the leaves.

use crate::mesh::{Bounds, MeshData, TreeMesh};
use crate::model::Materials;
use crate::tree::look::Look;
use glam::{Vec2, Vec3};
use image::{Rgba, RgbaImage};
use serde::{Deserialize, Serialize};

/// Height of the default 1-view baked texture in pixels.
pub const TEXTURE_HEIGHT: u32 = 512;
/// The allowed billboard view counts, around the trunk in even steps.
pub const VIEW_COUNTS: [u32; 3] = [1, 4, 8];
/// The allowed total atlas heights in pixels.
pub const ATLAS_SIZES: [u32; 3] = [512, 1024, 2048];
/// The current single-view default stays the default.
pub const DEFAULT_VIEWS: u32 = 1;
pub const DEFAULT_ATLAS_SIZE: u32 = 512;
/// Alpha above this value stays in the baked image.
const ALPHA_CUTOFF: u8 = 128;
/// How many pixels of colour are copied into the transparent border.
const BLEED_PIXELS: usize = 4;

/// Export settings for a billboard bake: views and total atlas height.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BillboardSettings {
    pub views: u32,
    pub atlas_size: u32,
}

impl Default for BillboardSettings {
    fn default() -> Self {
        Self {
            views: DEFAULT_VIEWS,
            atlas_size: DEFAULT_ATLAS_SIZE,
        }
    }
}

impl BillboardSettings {
    /// Snap hand-edited values to the nearest supported choice.
    pub fn clamped(self) -> Self {
        let views = nearest(&VIEW_COUNTS, self.views);
        let atlas_size = nearest(&ATLAS_SIZES, self.atlas_size);
        Self { views, atlas_size }
    }

    pub fn columns(self) -> u32 {
        match self.clamped().views {
            1 => 1,
            4 => 2,
            8 => 4,
            _ => 1,
        }
    }

    pub fn rows(self) -> u32 {
        match self.clamped().views {
            1 => 1,
            _ => 2,
        }
    }
}

fn nearest(choices: &[u32], value: u32) -> u32 {
    choices
        .iter()
        .copied()
        .min_by_key(|choice| choice.abs_diff(value))
        .unwrap_or(1)
}

/// The viewing angle of each cell, in degrees. 0 is the front, at +Z;
/// angles turn from +Z toward +X. Cells are stored row-major from top left.
pub fn view_angles(views: u32) -> Vec<f32> {
    match nearest(&VIEW_COUNTS, views) {
        1 => vec![0.0],
        4 => vec![0.0, 90.0, 180.0, 270.0],
        _ => (0..8).map(|index| index as f32 * 45.0).collect(),
    }
}

/// Metadata written into `lod.json` and the billboard GLB.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BillboardMeta {
    /// Number of views in the atlas.
    pub views: u32,
    /// Atlas grid columns.
    pub columns: u32,
    /// Atlas grid rows.
    pub rows: u32,
    /// Atlas size in pixels.
    pub atlas_width: u32,
    pub atlas_height: u32,
    /// One cell size in pixels.
    pub cell_width: u32,
    pub cell_height: u32,
    /// Camera azimuth of every cell, in degrees, row-major from top left.
    pub angles_degrees: Vec<f32>,
    /// How the grid is read.
    pub layout: String,
    /// How to compute the angle of a camera.
    pub angle_convention: String,
    /// Cell UV rectangles `[u0, v0, u1, v1]`, V down from the image top.
    pub cell_uv: Vec<[f32; 4]>,
    /// World size one view covers, in metres.
    pub world_width: f32,
    pub world_height: f32,
}

/// A baked billboard: two crossed quads plus the image they share.
#[derive(Clone, Debug)]
pub struct Billboard {
    /// The quads. `bark` is empty; both quads live in `leaves`.
    pub mesh: TreeMesh,
    /// Baked image with alpha. Row 0 is the top of the tree.
    pub texture: RgbaImage,
    /// Number of views in the image: 1, 4 or 8.
    pub views: u32,
    /// Atlas grid columns and rows.
    pub columns: u32,
    pub rows: u32,
    /// Camera azimuth of each cell, row-major.
    pub angles_degrees: Vec<f32>,
    /// Size of one view cell in pixels.
    pub cell_pixels: (u32, u32),
    /// World width and height one view covers, in metres.
    pub world_width: f32,
    pub world_height: f32,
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

    /// The UV rectangle `[u0, v0, u1, v1]` of one cell, V down from the top.
    pub fn cell_uv(&self, view: usize) -> [f32; 4] {
        let views = self.views.max(1) as usize;
        let index = view % views;
        let column = index as u32 % self.columns.max(1);
        let row = index as u32 / self.columns.max(1);
        let du = 1.0 / self.columns.max(1) as f32;
        let dv = 1.0 / self.rows.max(1) as f32;
        [
            column as f32 * du,
            row as f32 * dv,
            (column + 1) as f32 * du,
            (row + 1) as f32 * dv,
        ]
    }

    /// Pick the view nearest a camera azimuth in degrees around the tree's +Y,
    /// from +Z toward +X.
    pub fn view_index_for_azimuth(&self, azimuth_degrees: f32) -> usize {
        if self.angles_degrees.len() <= 1 {
            return 0;
        }
        let mut best = 0usize;
        let mut best_delta = 360.0f32;
        for (index, angle) in self.angles_degrees.iter().enumerate() {
            let delta = ((azimuth_degrees - angle + 180.0).rem_euclid(360.0) - 180.0).abs();
            if delta < best_delta {
                best_delta = delta;
                best = index;
            }
        }
        best
    }

    /// A copy of the billboard mesh whose UVs sample one atlas cell.
    pub fn view_mesh(&self, view: usize) -> TreeMesh {
        let mut mesh = self.mesh.clone();
        let [u0, v0, u1, v1] = self.cell_uv(view);
        for uv in &mut mesh.leaves.uvs {
            uv[0] = u0 + uv[0] * (u1 - u0);
            uv[1] = v0 + uv[1] * (v1 - v0);
        }
        mesh
    }

    /// The metadata that lets an engine pick the cell nearest its camera.
    pub fn metadata(&self) -> BillboardMeta {
        let (atlas_width, atlas_height) = self.texture.dimensions();
        BillboardMeta {
            views: self.views,
            columns: self.columns,
            rows: self.rows,
            atlas_width,
            atlas_height,
            cell_width: self.cell_pixels.0,
            cell_height: self.cell_pixels.1,
            angles_degrees: self.angles_degrees.clone(),
            layout: "row-major from top-left; cell 0 is the top-left".to_owned(),
            angle_convention:
                "camera azimuth in degrees around +Y from +Z toward +X: atan2(camera.x - tree.x, camera.z - tree.z)"
                    .to_owned(),
            cell_uv: (0..self.views as usize)
                .map(|view| self.cell_uv(view))
                .collect(),
            world_width: self.world_width,
            world_height: self.world_height,
        }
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
    bake_with_settings(tree, materials, planes, BillboardSettings::default())
}

/// Bake with `planes` quads and the chosen view count and atlas size.
pub fn bake_with_settings(
    tree: &TreeMesh,
    materials: &Materials,
    planes: u32,
    settings: BillboardSettings,
) -> Result<Billboard, String> {
    bake_with_settings_look(tree, materials, planes, settings, &Look::default())
}

/// Bake with the chosen view count, atlas size and scene look. The height fog
/// of the look runs along the bake camera rays through the same
/// `Look::fog_optical_depth` the viewport shader and software preview use, so
/// a far tree's lower leaves take more veil than its crown in the baked image.
pub fn bake_with_settings_look(
    tree: &TreeMesh,
    materials: &Materials,
    planes: u32,
    settings: BillboardSettings,
    look: &Look,
) -> Result<Billboard, String> {
    let settings = settings.clamped();
    let resolved = materials.billboard_materials();
    let materials = &resolved;
    let bounds = tree.bounds;
    if !bounds.is_valid() {
        return Err("The tree has no bounds, so it cannot be baked.".to_owned());
    }
    let size = bounds.size().max(Vec3::splat(0.001));
    let height = size.y;
    let columns = settings.columns();
    let rows = settings.rows();
    let cell_height = (settings.atlas_size / rows).max(16);
    let angles = view_angles(settings.views);
    // One view keeps the old front framing. Several views share one framing
    // around the trunk that fits every chosen angle without clipping, so the
    // cells line up when an engine swaps them.
    let world_width = if settings.views == 1 {
        size.x
    } else {
        rotated_width(tree, &bounds, &angles)
    };
    let world_height = height;
    let cell_width = ((cell_height as f32 * world_width / height).round() as u32)
        .clamp(32, (cell_height * 2).max(32));
    let atlas_width = cell_width * columns;
    let atlas_height = cell_height * rows;
    let leaf_texture = load_leaf_texture(materials)?;

    let mut texture = RgbaImage::from_pixel(atlas_width, atlas_height, Rgba([0, 0, 0, 0]));
    for (view, angle) in angles.iter().enumerate() {
        let cell = render_view(
            tree,
            materials,
            leaf_texture.as_ref(),
            &bounds,
            world_width,
            world_height,
            cell_width,
            cell_height,
            *angle,
            look,
        );
        let column = view as u32 % columns;
        let row = view as u32 / columns;
        for y in 0..cell_height {
            for x in 0..cell_width {
                let pixel = *cell.get_pixel(x, y);
                texture.put_pixel(column * cell_width + x, row * cell_height + y, pixel);
            }
        }
    }

    let planes = planes.clamp(1, 3);
    let mesh = if settings.views == 1 && (world_width - size.x).abs() < 1e-6 {
        crossed_quads(&bounds, planes)
    } else {
        let center = bounds.center();
        let half = world_width * 0.5;
        let square = Bounds {
            min: Vec3::new(center.x - half, bounds.min.y, center.z - half),
            max: Vec3::new(center.x + half, bounds.max.y, center.z + half),
        };
        crossed_quads(&square, planes)
    };
    Ok(Billboard {
        mesh,
        texture,
        views: settings.views,
        columns,
        rows,
        angles_degrees: angles,
        cell_pixels: (cell_width, cell_height),
        world_width,
        world_height,
    })
}

#[allow(clippy::too_many_arguments)]
fn render_view(
    tree: &TreeMesh,
    materials: &Materials,
    leaf_texture: Option<&RgbaImage>,
    bounds: &Bounds,
    world_width: f32,
    world_height: f32,
    width: u32,
    height: u32,
    angle: f32,
    look: &Look,
) -> RgbaImage {
    let center = bounds.center();
    let half_width = world_width * 0.5;
    let top = bounds.max.y;
    let radians = angle.to_radians();
    let (sin, cos) = radians.sin_cos();
    let turn = |p: Vec3| {
        let dx = p.x - center.x;
        let dz = p.z - center.z;
        // Screen x and depth for a camera at azimuth `angle`: at 0 the camera
        // is on +Z looking at the tree, so screen x is +X.
        Vec3::new(dx * cos - dz * sin, p.y, dx * sin + dz * cos)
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
    // The bake camera position for height fog: the same three-quarter framing
    // the software preview uses, 2 x the largest tree dimension from centre.
    let max_dim = bounds.size().max_element().max(0.1);
    let elevation = 0.203_96_f32;
    let horizontal = (1.0 - elevation * elevation).sqrt();
    let bake_eye = center
        + Vec3::new(
            radians.sin() * horizontal,
            elevation,
            radians.cos() * horizontal,
        ) * (max_dim * 2.0);

    let bark = materials.tinted_bark();
    let leaves = materials.tinted_leaves();
    let bump = materials.bark_bump.clamp(0.0, 1.0);
    let wet = materials.bark_wetness.clamp(0.0, 1.0);
    let translucency = materials.leaf_translucency.clamp(0.0, 1.0);
    let subsurface = materials.subsurface.clamp(0.0, 1.0);
    let snow_amount = materials.effective_snow();
    let snow_colour = materials.snow_colour();
    let height_span = (bounds.max.y - bounds.min.y).max(1e-4);
    let mut cache = std::collections::HashMap::new();
    for (data, color, leaf) in [(&tree.bark, bark, false), (&tree.leaves, leaves, true)] {
        let graph = if leaf {
            materials.shaders.leaf.as_ref()
        } else {
            materials.shaders.bark.as_ref()
        };
        for triangle in data.indices.chunks_exact(3) {
            let mut points = [Vec2::ZERO; 3];
            let mut uvs = [Vec2::ZERO; 3];
            let mut depths = [0.0f32; 3];
            let mut turned = [Vec3::ZERO; 3];
            let mut world_points = [Vec3::ZERO; 3];
            let mut aos = [1.0f32; 3];
            let mut visible = true;
            for slot in 0..3 {
                let index = triangle[slot] as usize;
                let Some(position) = data.positions.get(index) else {
                    visible = false;
                    break;
                };
                let world_point = Vec3::from_array(*position);
                world_points[slot] = world_point;
                let point = turn(world_point);
                turned[slot] = point;
                points[slot] = to_pixel(point);
                depths[slot] = point.z;
                uvs[slot] = data
                    .uvs
                    .get(index)
                    .map(|uv| Vec2::from_array(*uv))
                    .unwrap_or(Vec2::ZERO);
                aos[slot] = data.ao.get(index).copied().unwrap_or(1.0);
            }
            if !visible {
                continue;
            }
            let mut color = color;
            let mut translucency = translucency;
            if let Some(graph) = graph {
                let shaded = crate::tree::shader::evaluate_triangle_with_context(
                    graph,
                    color,
                    &data.positions,
                    &data.normals,
                    &data.uvs,
                    &data.ao,
                    triangle,
                    bounds.min.y,
                    height_span,
                    snow_amount,
                    &mut cache,
                    crate::tree::shader::plant_random(materials.material_seed),
                );
                color = shaded.base_color;
                if leaf {
                    translucency = shaded.translucency.clamp(0.0, 1.0);
                }
            }

            let normal = (turned[1] - turned[0])
                .cross(turned[2] - turned[0])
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

                    let ao = (w0 * aos[0] + w1 * aos[1] + w2 * aos[2]).clamp(0.0, 1.0);
                    let mut rgb = [color[0] * ao, color[1] * ao, color[2] * ao];
                    if leaf {
                        let uv = uvs[0] * w0 + uvs[1] * w1 + uvs[2] * w2;
                        if let Some(texture) = leaf_texture {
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
                    // Snow crust cover with soft noisy edges, bright top and
                    // blue flanks: the same rule as the viewport and preview.
                    let cover = crate::export::snow::snow_cover_cpu(
                        normal.to_array(),
                        turned[0].to_array(),
                        snow_amount,
                    );
                    if cover > 0.0 {
                        let albedo = crate::export::snow::snow_albedo_cpu(normal.to_array(), shade);
                        for channel in 0..3 {
                            let snow_c = snow_colour[channel] * albedo[channel];
                            rgb[channel] += (snow_c - rgb[channel]) * cover;
                        }
                    }
                    depth[slot] = z;
                    let mut out = [rgb[0] * shade, rgb[1] * shade, rgb[2] * shade];
                    if leaf {
                        let gain = 1.0 + translucency * 0.38 + subsurface * 0.12;
                        let warmth = [
                            1.0 + translucency * 0.16,
                            1.0 + translucency * 0.20,
                            1.0 - translucency * 0.08,
                        ];
                        for channel in 0..3 {
                            out[channel] = (out[channel] * gain * warmth[channel]
                                + rgb[channel] * translucency * 0.10)
                                .clamp(0.0, 1.0);
                        }
                    } else {
                        let ridge = (x as f32 * 0.73 + y as f32 * 0.37).sin() * 0.5 + 0.5;
                        for channel in 0..3 {
                            let sheen = [0.07, 0.09, 0.11][channel] * wet * (0.35 + 0.65 * ridge);
                            out[channel] = (out[channel] * (1.0 - wet * 0.22)
                                + rgb[channel] * shade * bump * 0.45 * (ridge - 0.5)
                                + sheen)
                                .clamp(0.0, 1.0);
                        }
                    }
                    // Height fog along the bake camera ray: the same shared
                    // profile as the viewport, preview and headless render.
                    let world = world_points[0] * w0 + world_points[1] * w1 + world_points[2] * w2;
                    let (fog, fog_colour) = look.fog_at(bake_eye.to_array(), world.to_array());
                    if fog > 0.0 {
                        for channel in 0..3 {
                            out[channel] = (out[channel] * (1.0 - fog) + fog_colour[channel] * fog)
                                .clamp(0.0, 1.0);
                        }
                    }
                    let pixel = [
                        (out[0] * 255.0).clamp(0.0, 255.0) as u8,
                        (out[1] * 255.0).clamp(0.0, 255.0) as u8,
                        (out[2] * 255.0).clamp(0.0, 255.0) as u8,
                        255,
                    ];
                    texture.put_pixel(x as u32, y as u32, Rgba(pixel));
                }
            }
        }
    }

    bleed_colour(&mut texture);
    texture
}

/// The widest horizontal span of every vertex over the chosen view angles,
/// measured from the bounds center.
fn rotated_width(tree: &TreeMesh, bounds: &Bounds, angles: &[f32]) -> f32 {
    let center = bounds.center();
    let mut half = 0.0f32;
    for angle in angles {
        let (sin, cos) = angle.to_radians().sin_cos();
        for data in [&tree.bark, &tree.leaves] {
            for position in &data.positions {
                let dx = position[0] - center.x;
                let dz = position[2] - center.z;
                half = half.max((dx * cos - dz * sin).abs());
            }
        }
    }
    (half * 2.0).max(0.001)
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
            roots: MeshData::default(),
            leaves,
            bounds,
            skeleton: Default::default(),
            bark_tube: Vec::new(),
            leaf_tube: Vec::new(),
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
        roots: MeshData::default(),
        leaves,
        bounds,
        skeleton: Default::default(),
        bark_tube: Vec::new(),
        leaf_tube: Vec::new(),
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
        data.sway_response.push(1.0);
        data.flutter_response.push(1.0);
    }
    data.indices
        .extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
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
