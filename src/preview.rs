//! Software renderer for offline previews. It needs no GPU and no window.
//!
//! It draws a tree with the same simple directional light as the viewport and a
//! z-buffer. The caller passes the bounds that set the camera, so every frame of
//! an animation uses the same view. A second entry point draws a textured,
//! alpha-tested mesh, which is how the billboard is checked without a GPU.

use crate::mesh::{Bounds, MeshData, TreeMesh};
use glam::{Mat4, Vec2, Vec3, Vec4};
use image::{Rgb, RgbImage, RgbaImage};

struct Triangle {
    points: [Vec3; 3],
    uvs: Option<[Vec2; 3]>,
    color: [f32; 3],
    /// Apply the preview light. A baked texture is already shaded.
    lit: bool,
}

/// One triangle of a frame that has its own camera, such as a forest.
#[derive(Clone, Copy, Debug)]
pub struct SoupTriangle {
    pub points: [Vec3; 3],
    /// Texture coordinates, for a card that samples an image.
    pub uvs: Option<[Vec2; 3]>,
    pub color: [f32; 3],
    /// Apply the preview light.
    pub lit: bool,
}

impl From<SoupTriangle> for Triangle {
    fn from(triangle: SoupTriangle) -> Self {
        Self {
            points: triangle.points,
            uvs: triangle.uvs,
            color: triangle.color,
            lit: triangle.lit,
        }
    }
}

/// A camera placed by the caller, in meters. There is no automatic fit, so a
/// whole forest and one close tree can be framed the same way.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SoupCamera {
    pub eye: Vec3,
    pub target: Vec3,
    /// Vertical field of view, in degrees.
    pub fov_degrees: f32,
}

/// The three-quarter view used by the preset and wind sheets.
pub const DEFAULT_AZIMUTH: f32 = 36.53;

/// Render `tree` from a fixed three-quarter view. `framing` sets the camera and
/// must stay the same across frames if you compare them.
pub fn render_tree(
    tree: &TreeMesh,
    bark_color: [f32; 3],
    leaf_color: [f32; 3],
    width: usize,
    height: usize,
    framing: Bounds,
) -> RgbImage {
    let materials = crate::model::Materials {
        bark_color,
        leaf_color,
        ..Default::default()
    };
    render_tree_materials(tree, &materials, width, height, framing)
}

/// Render `tree` with the full materials: bark and leaf colours, and snow or
/// frost on upward-facing bark and leaf triangles. The CLI preview uses this,
/// so `grove render --season winter` shows the same white cover as the app.
pub fn render_tree_materials(
    tree: &TreeMesh,
    materials: &crate::model::Materials,
    width: usize,
    height: usize,
    framing: Bounds,
) -> RgbImage {
    render_tree_materials_for_lod(tree, materials, 0, width, height, framing)
}

/// Render `tree` with the material values of one LOD level: its overrides on
/// top of the base Materials, so the software preview shows the same per-LOD
/// colours and roughness as the viewport and exports.
pub fn render_tree_materials_for_lod(
    tree: &TreeMesh,
    materials: &crate::model::Materials,
    level: usize,
    width: usize,
    height: usize,
    framing: Bounds,
) -> RgbImage {
    let resolved = materials.for_lod(level);
    render_scene_materials(tree, None, &resolved, width, height, framing)
}

/// Render the single-tree scene: the tree with its full materials, plus the
/// ground props (grass tufts, rocks and stones) when they are given. The props
/// carry their colour in their vertex colours, so they draw without a
/// material.
pub fn render_scene_materials(
    tree: &TreeMesh,
    props: Option<&crate::tree::props::GroundPropsMesh>,
    materials: &crate::model::Materials,
    width: usize,
    height: usize,
    framing: Bounds,
) -> RgbImage {
    render_scene_materials_look(
        tree,
        props,
        materials,
        &crate::tree::look::Look::default(),
        width,
        height,
        framing,
    )
}

/// Render the single-tree scene with the lighting and look: sun colour and
/// strength, ambient fill, sky bounce, shadow, fog and the image grade. The
/// software preview follows the same look as the viewport, so a headless
/// render or a thumbnail keeps the chosen light.
#[allow(clippy::too_many_arguments)]
pub fn render_scene_materials_look(
    tree: &TreeMesh,
    props: Option<&crate::tree::props::GroundPropsMesh>,
    materials: &crate::model::Materials,
    look: &crate::tree::look::Look,
    width: usize,
    height: usize,
    framing: Bounds,
) -> RgbImage {
    let resolved = materials.for_lod(0);
    let materials = &resolved;
    let mut triangles = Vec::with_capacity(tree.triangle_count());
    let snow = materials.effective_snow();
    let snow_color = materials.snow_colour();
    let bark = materials.tinted_bark();
    let leaves = materials.tinted_leaves();
    let bump = materials.bark_bump.clamp(0.0, 1.0);
    let wet = materials.bark_wetness.clamp(0.0, 1.0);
    let translucency = materials.leaf_translucency.clamp(0.0, 1.0);
    let subsurface = materials.subsurface.clamp(0.0, 1.0);
    let bounds_min_y = tree.bounds.min.y;
    let bounds_span_y = (tree.bounds.max.y - tree.bounds.min.y).max(1e-4);
    let mut cache = std::collections::HashMap::new();
    for (mesh, base, leaf) in [
        (&tree.bark, bark, false),
        (&tree.roots, bark, false),
        (&tree.leaves, leaves, true),
    ] {
        let graph = if leaf {
            materials.shaders.leaf.as_ref()
        } else {
            materials.shaders.bark.as_ref()
        };
        for (triangle_index, triangle) in mesh.indices.chunks_exact(3).enumerate() {
            let point = |slot: u32| {
                mesh.positions
                    .get(slot as usize)
                    .map(|p| Vec3::from_array(*p))
                    .unwrap_or(Vec3::ZERO)
            };
            let tint = triangle_tint(mesh, triangle);
            // Soft canopy shade baked per vertex: the crown edge is brighter
            // than the leaves inside it. A mesh without shade stays at 1.
            let canopy = triangle_shade(mesh, triangle);
            let mut base_colour = base;
            let mut graph_translucency = translucency;
            if let Some(graph) = graph {
                let shaded = crate::tree::shader::evaluate_triangle_with_context(
                    graph,
                    base,
                    &mesh.positions,
                    &mesh.normals,
                    &mesh.uvs,
                    &mesh.ao,
                    triangle,
                    bounds_min_y,
                    bounds_span_y,
                    snow,
                    &mut cache,
                    crate::tree::shader::plant_random(materials.material_seed),
                );
                base_colour = shaded.base_color;
                if leaf {
                    graph_translucency = shaded.translucency.clamp(0.0, 1.0);
                }
            }
            let mut color = [
                base_colour[0] * tint[0],
                base_colour[1] * tint[1],
                base_colour[2] * tint[2],
            ];
            if leaf {
                // Translucency and subsurface lighten the shaded leaf card.
                let gain = 1.0 + graph_translucency * 0.38 + subsurface * 0.12;
                let warmth = [
                    1.0 + graph_translucency * 0.16,
                    1.0 + graph_translucency * 0.20,
                    1.0 - graph_translucency * 0.08,
                ];
                let shade = 0.56 + 0.44 * canopy;
                for channel in 0..3 {
                    color[channel] =
                        (color[channel] * gain * warmth[channel] * shade).clamp(0.0, 1.0);
                }
            } else {
                // Bump adds a ridge pattern; wetness darkens and adds sheen.
                let ridge = ((triangle_index * 37 + 11) % 17) as f32 / 16.0;
                let shade = 0.66 + 0.34 * canopy;
                for channel in 0..3 {
                    let sheen = [0.07, 0.09, 0.11][channel] * wet * (0.35 + 0.65 * ridge);
                    color[channel] =
                        (color[channel] * (1.0 - wet * 0.22) * (1.0 + bump * 0.45 * (ridge - 0.5))
                            + sheen)
                            * shade;
                    color[channel] = color[channel].clamp(0.0, 1.0);
                }
            }
            let normal_y = triangle
                .iter()
                .map(|index| {
                    mesh.normals
                        .get(*index as usize)
                        .map(|normal| normal[1])
                        .unwrap_or(0.0)
                })
                .sum::<f32>()
                / 3.0;
            let normal_avg = triangle
                .iter()
                .map(|index| {
                    mesh.normals
                        .get(*index as usize)
                        .map(|normal| Vec3::from_array(*normal))
                        .unwrap_or(Vec3::ZERO)
                })
                .sum::<Vec3>()
                / 3.0;
            let centre = (point(triangle[0]) + point(triangle[1]) + point(triangle[2])) / 3.0;
            let cover =
                crate::export::snow::snow_cover_cpu(normal_avg.to_array(), centre.to_array(), snow);
            if cover > 0.0 {
                // Snow albedo: a bright top and blue shade on the flanks.
                let albedo = crate::export::snow::snow_albedo_cpu(normal_avg.to_array(), canopy);
                for channel in 0..3 {
                    let snow_c = snow_color[channel] * albedo[channel];
                    color[channel] += (snow_c - color[channel]) * cover;
                }
            }
            let _ = normal_y;
            triangles.push(Triangle {
                points: [point(triangle[0]), point(triangle[1]), point(triangle[2])],
                uvs: None,
                color,
                lit: true,
            });
        }
    }
    // Snow crust: real thickness on top of the snowy bark faces and leaf
    // clusters, with a bright top and blue flanks. The same crust builder the
    // glTF and OBJ writers use draws here, so the preview shows real snow.
    if snow > 0.0 {
        let thickness = (tree.bounds.size().y * 0.011).clamp(0.02, 0.09);
        for (mesh, seed) in [(&tree.bark, 11u64), (&tree.leaves, 23u64)] {
            let crust = crate::export::snow::build_snow_crust(mesh, snow, thickness, seed);
            for triangle in crust.indices.chunks_exact(3) {
                let point = |slot: u32| {
                    crust
                        .positions
                        .get(slot as usize)
                        .map(|p| Vec3::from_array(*p))
                        .unwrap_or(Vec3::ZERO)
                };
                let mut colour = [0.0f32; 3];
                for index in triangle {
                    let c = crust
                        .colors
                        .get(*index as usize)
                        .copied()
                        .unwrap_or([1.0, 1.0, 1.0]);
                    for channel in 0..3 {
                        colour[channel] += c[channel] / 3.0;
                    }
                }
                // The snow material colour is the same sRGB snow colour the
                // shader and the glTF material use.
                let colour = [
                    (colour[0] * snow_color[0]).clamp(0.0, 1.0),
                    (colour[1] * snow_color[1]).clamp(0.0, 1.0),
                    (colour[2] * snow_color[2]).clamp(0.0, 1.0),
                ];
                triangles.push(Triangle {
                    points: [point(triangle[0]), point(triangle[1]), point(triangle[2])],
                    uvs: None,
                    color: colour,
                    lit: true,
                });
            }
        }
    }
    // Ground props: vertex colours are sRGB, and the software preview lights
    // in sRGB too. The baked ground shade darkens the grass under the crown.
    if let Some(props) = props {
        for (mesh, leaf) in [(&props.grass, true), (&props.rocks, false)] {
            for triangle in mesh.indices.chunks_exact(3) {
                let point = |slot: u32| {
                    mesh.positions
                        .get(slot as usize)
                        .map(|p| Vec3::from_array(*p))
                        .unwrap_or(Vec3::ZERO)
                };
                let tint = triangle_tint(mesh, triangle);
                let canopy = triangle_shade(mesh, triangle);
                let gain = if leaf {
                    0.86 + 0.46 * canopy
                } else {
                    0.92 + 0.32 * canopy
                };
                let colour = [
                    (tint[0] * gain).clamp(0.0, 1.0),
                    (tint[1] * gain).clamp(0.0, 1.0),
                    (tint[2] * gain).clamp(0.0, 1.0),
                ];
                triangles.push(Triangle {
                    points: [point(triangle[0]), point(triangle[1]), point(triangle[2])],
                    uvs: None,
                    color: colour,
                    lit: true,
                });
            }
        }
    }
    rasterize(
        triangles,
        None,
        width,
        height,
        framing,
        DEFAULT_AZIMUTH,
        false,
        look.preview(),
    )
}

/// Render `tree` with the camera turned `azimuth_degrees` around the tree.
/// Azimuth 0 looks at the front of the tree, along -Z.
#[allow(clippy::too_many_arguments)]
pub fn render_tree_view(
    tree: &TreeMesh,
    bark_color: [f32; 3],
    leaf_color: [f32; 3],
    width: usize,
    height: usize,
    framing: Bounds,
    azimuth_degrees: f32,
) -> RgbImage {
    let mut triangles = Vec::with_capacity(tree.triangle_count());
    for (mesh, color) in [
        (&tree.bark, bark_color),
        (&tree.roots, bark_color),
        (&tree.leaves, leaf_color),
    ] {
        for triangle in mesh.indices.chunks_exact(3) {
            let point = |slot: u32| {
                mesh.positions
                    .get(slot as usize)
                    .map(|p| Vec3::from_array(*p))
                    .unwrap_or(Vec3::ZERO)
            };
            let tint = triangle_tint(mesh, triangle);
            triangles.push(Triangle {
                points: [point(triangle[0]), point(triangle[1]), point(triangle[2])],
                uvs: None,
                color: [color[0] * tint[0], color[1] * tint[1], color[2] * tint[2]],
                lit: true,
            });
        }
    }
    rasterize(
        triangles,
        None,
        width,
        height,
        framing,
        azimuth_degrees,
        false,
        crate::tree::look::PreviewLight::default(),
    )
}

/// The average colour multiplier of one triangle. A mesh without colours is
/// white, so older meshes keep their material colour.
fn triangle_tint(mesh: &MeshData, triangle: &[u32]) -> [f32; 3] {
    let mut tint = [0.0; 3];
    for index in triangle {
        let color = crate::tree::bake::vertex_colour(mesh, *index as usize);
        for channel in 0..3 {
            tint[channel] += color[channel] / 3.0;
        }
    }
    tint
}

/// The average canopy shade of one triangle. A mesh without shade is 1.
fn triangle_shade(mesh: &MeshData, triangle: &[u32]) -> f32 {
    let mut shade = 0.0;
    for index in triangle {
        shade += mesh.shade.get(*index as usize).copied().unwrap_or(1.0) / 3.0;
    }
    shade.clamp(0.0, 1.0)
}

/// Render a textured, alpha-tested mesh from the same camera as `render_tree`.
/// The billboard uses this so its silhouette can be compared with LOD0.
pub fn render_textured(
    mesh: &TreeMesh,
    texture: &RgbaImage,
    width: usize,
    height: usize,
    framing: Bounds,
) -> RgbImage {
    render_textured_view(mesh, texture, width, height, framing, DEFAULT_AZIMUTH)
}

/// Render a textured mesh with the camera turned `azimuth_degrees`.
pub fn render_textured_view(
    mesh: &TreeMesh,
    texture: &RgbaImage,
    width: usize,
    height: usize,
    framing: Bounds,
    azimuth_degrees: f32,
) -> RgbImage {
    let mut triangles = Vec::with_capacity(mesh.triangle_count());
    for data in [&mesh.bark, &mesh.roots, &mesh.leaves] {
        for triangle in data.indices.chunks_exact(3) {
            let mut points = [Vec3::ZERO; 3];
            let mut uvs = [Vec2::ZERO; 3];
            for slot in 0..3 {
                let index = triangle[slot] as usize;
                points[slot] = data
                    .positions
                    .get(index)
                    .map(|p| Vec3::from_array(*p))
                    .unwrap_or(Vec3::ZERO);
                uvs[slot] = data
                    .uvs
                    .get(index)
                    .map(|uv| Vec2::from_array(*uv))
                    .unwrap_or(Vec2::ZERO);
            }
            triangles.push(Triangle {
                points,
                uvs: Some(uvs),
                color: [1.0, 1.0, 1.0],
                lit: false,
            });
        }
    }
    rasterize(
        triangles,
        Some(texture),
        width,
        height,
        framing,
        azimuth_degrees,
        false,
        crate::tree::look::PreviewLight::default(),
    )
}

/// Render `tree` from the front with an orthographic camera.
///
/// This is the projection the billboard bake uses, so a billboard drawn with
/// the same framing matches the tree silhouette one to one.
pub fn render_tree_ortho(
    tree: &TreeMesh,
    bark_color: [f32; 3],
    leaf_color: [f32; 3],
    width: usize,
    height: usize,
    framing: Bounds,
) -> RgbImage {
    let mut triangles = Vec::with_capacity(tree.triangle_count());
    for (mesh, color) in [
        (&tree.bark, bark_color),
        (&tree.roots, bark_color),
        (&tree.leaves, leaf_color),
    ] {
        for triangle in mesh.indices.chunks_exact(3) {
            let point = |slot: u32| {
                mesh.positions
                    .get(slot as usize)
                    .map(|p| Vec3::from_array(*p))
                    .unwrap_or(Vec3::ZERO)
            };
            let tint = triangle_tint(mesh, triangle);
            triangles.push(Triangle {
                points: [point(triangle[0]), point(triangle[1]), point(triangle[2])],
                uvs: None,
                color: [color[0] * tint[0], color[1] * tint[1], color[2] * tint[2]],
                lit: true,
            });
        }
    }
    rasterize(
        triangles,
        None,
        width,
        height,
        framing,
        0.0,
        true,
        crate::tree::look::PreviewLight::default(),
    )
}

/// Render a textured mesh from the front with the same orthographic camera as
/// [`render_tree_ortho`].
pub fn render_textured_ortho(
    mesh: &TreeMesh,
    texture: &RgbaImage,
    width: usize,
    height: usize,
    framing: Bounds,
) -> RgbImage {
    let mut triangles = Vec::with_capacity(mesh.triangle_count());
    for data in [&mesh.bark, &mesh.roots, &mesh.leaves] {
        for triangle in data.indices.chunks_exact(3) {
            let mut points = [Vec3::ZERO; 3];
            let mut uvs = [Vec2::ZERO; 3];
            for slot in 0..3 {
                let index = triangle[slot] as usize;
                points[slot] = data
                    .positions
                    .get(index)
                    .map(|p| Vec3::from_array(*p))
                    .unwrap_or(Vec3::ZERO);
                uvs[slot] = data
                    .uvs
                    .get(index)
                    .map(|uv| Vec2::from_array(*uv))
                    .unwrap_or(Vec2::ZERO);
            }
            triangles.push(Triangle {
                points,
                uvs: Some(uvs),
                color: [1.0, 1.0, 1.0],
                lit: false,
            });
        }
    }
    rasterize(
        triangles,
        Some(texture),
        width,
        height,
        framing,
        0.0,
        true,
        crate::tree::look::PreviewLight::default(),
    )
}

fn rasterize(
    triangles: Vec<Triangle>,
    texture: Option<&RgbaImage>,
    width: usize,
    height: usize,
    framing: Bounds,
    azimuth_degrees: f32,
    orthographic: bool,
    light: crate::tree::look::PreviewLight,
) -> RgbImage {
    let width = width.max(1);
    let height = height.max(1);
    if triangles.is_empty() {
        return image_from(background(width, height, light.backdrop), width, height);
    }

    let bounds = if framing.is_valid() {
        framing
    } else {
        let mut bounds = Bounds::default();
        for triangle in &triangles {
            for point in triangle.points {
                bounds.add(point);
            }
        }
        bounds
    };
    if !bounds.is_valid() {
        return image_from(background(width, height, light.backdrop), width, height);
    }
    let cam = Framing::new(bounds, width, height, azimuth_degrees, orthographic);
    fill(&cam, &triangles, texture, width, height, light)
}

/// Fill one frame with the placed camera. This is the shared body of every
/// preview: the auto-framed sheets and the explicit-camera forest frames.
fn fill(
    cam: &Framing,
    triangles: &[Triangle],
    texture: Option<&RgbaImage>,
    width: usize,
    height: usize,
    light: crate::tree::look::PreviewLight,
) -> RgbImage {
    let mut pixels = background(width, height, light.backdrop);
    let eye = cam.eye;
    let forward = cam.forward;
    let right = cam.right;
    let up = cam.up;
    let focal = cam.focal;
    let scale = cam.scale;
    let offset_x = cam.offset_x;
    let offset_y = cam.offset_y;

    let mut depth = vec![f32::NEG_INFINITY; width * height];
    let sun_vec = Vec3::from_array(light.sun_dir).normalize_or_zero();

    for triangle in triangles {
        let mut corners = [(0.0f32, 0.0f32, Vec2::ZERO, 0.0f32); 3];
        let mut visible = true;
        for (slot, point) in triangle.points.iter().enumerate() {
            let Some((x, y, depth_value)) =
                project_with_depth(*point, eye, forward, right, up, focal, cam.orthographic)
            else {
                visible = false;
                break;
            };
            let uv = triangle.uvs.map(|uvs| uvs[slot]).unwrap_or(Vec2::ZERO);
            corners[slot] = (x * scale + offset_x, y * scale + offset_y, uv, depth_value);
        }
        if !visible {
            continue;
        }
        let [pa, pb, pc] = corners;
        let normal = (triangle.points[1] - triangle.points[0])
            .cross(triangle.points[2] - triangle.points[0])
            .normalize_or_zero();
        // Sun, ambient fill and ground bounce from the look. The preview
        // treats a surface as two-sided like the old fixed light did.
        let mut lit_rgb = [1.0f32; 3];
        if triangle.lit {
            let ndl = normal.dot(sun_vec).abs();
            let wrap = ((ndl + 0.30 * 0.30) / 1.09).clamp(0.0, 1.0);
            let soft = wrap * wrap * (3.0 - 2.0 * wrap);
            let sky = 0.55 + 0.35 * normal.y.abs().clamp(0.0, 1.0);
            let bounce = normal.y.min(0.0).abs();
            for channel in 0..3 {
                lit_rgb[channel] = light.sun[channel] * soft * 0.95
                    + light.ambient[channel] * sky * 0.46
                    + light.bounce[channel] * bounce * 0.30;
            }
        }
        let min_x = pa.0.min(pb.0).min(pc.0).floor().max(0.0) as i32;
        let max_x = (pa.0.max(pb.0).max(pc.0).ceil() as i32).min(width as i32 - 1);
        let min_y = pa.1.min(pb.1).min(pc.1).floor().max(0.0) as i32;
        let max_y = (pa.1.max(pb.1).max(pc.1).ceil() as i32).min(height as i32 - 1);
        if min_x > max_x || min_y > max_y {
            continue;
        }
        let denominator = (pb.1 - pc.1) * (pa.0 - pc.0) + (pc.0 - pb.0) * (pa.1 - pc.1);
        if denominator.abs() < 1e-9 {
            continue;
        }
        for y in min_y..=max_y {
            for x in min_x..=max_x {
                let px = x as f32 + 0.5;
                let py = y as f32 + 0.5;
                let w0 = ((pb.1 - pc.1) * (px - pc.0) + (pc.0 - pb.0) * (py - pc.1)) / denominator;
                let w1 = ((pc.1 - pa.1) * (px - pc.0) + (pa.0 - pc.0) * (py - pc.1)) / denominator;
                let w2 = 1.0 - w0 - w1;
                if w0 < 0.0 || w1 < 0.0 || w2 < 0.0 {
                    continue;
                }
                let mut color = triangle.color;
                if let Some(texture) = texture.filter(|_| triangle.uvs.is_some()) {
                    let uv = pa.2 * w0 + pb.2 * w1 + pc.2 * w2;
                    let texel = sample(texture, uv);
                    if texel[3] < 128 {
                        continue;
                    }
                    color = [
                        texel[0] as f32 / 255.0,
                        texel[1] as f32 / 255.0,
                        texel[2] as f32 / 255.0,
                    ];
                }
                let depth_value = w0 * pa.3 + w1 * pb.3 + w2 * pc.3;
                let index = y as usize * width + x as usize;
                if depth_value > depth[index] {
                    depth[index] = depth_value;
                    let mut shaded = [
                        color[0] * lit_rgb[0],
                        color[1] * lit_rgb[1],
                        color[2] * lit_rgb[2],
                    ];
                    // Height fog along the view ray through the same density
                    // profile the viewport shader integrates: every pixel gets
                    // its own veil from its own world position.
                    let world =
                        triangle.points[0] * w0 + triangle.points[1] * w1 + triangle.points[2] * w2;
                    let (fog, fog_colour) = light.fog_at(eye.to_array(), world.to_array());
                    if fog > 0.0 {
                        for channel in 0..3 {
                            shaded[channel] =
                                shaded[channel] * (1.0 - fog) + fog_colour[channel] * fog;
                        }
                    }
                    let shaded = light.finish(shaded);
                    let i = index * 3;
                    pixels[i] = (shaded[0] * 255.0).clamp(0.0, 255.0) as u8;
                    pixels[i + 1] = (shaded[1] * 255.0).clamp(0.0, 255.0) as u8;
                    pixels[i + 2] = (shaded[2] * 255.0).clamp(0.0, 255.0) as u8;
                }
            }
        }
    }

    image_from(pixels, width, height)
}

/// The camera that frames a tree in the software preview. The headless wgpu
/// renderer uses the same framing, so the two images can be compared.
struct Framing {
    eye: Vec3,
    forward: Vec3,
    right: Vec3,
    up: Vec3,
    focal: f32,
    scale: f32,
    offset_x: f32,
    offset_y: f32,
    near: f32,
    far: f32,
    width: usize,
    height: usize,
    /// An orthographic view keeps meters; the billboard check uses it.
    orthographic: bool,
}

impl Framing {
    fn new(
        bounds: Bounds,
        width: usize,
        height: usize,
        azimuth_degrees: f32,
        orthographic: bool,
    ) -> Self {
        let center = bounds.center();
        let size = bounds.size().max(Vec3::splat(0.1));
        let max_dim = size.max_element().max(0.1);

        // A three-quarter view, a little above the middle of the tree. The
        // orthographic check looks straight at the front, like the bake.
        let azimuth = azimuth_degrees.to_radians();
        let elevation = if orthographic { 0.0 } else { 0.203_96_f32 };
        let horizontal = (1.0 - elevation * elevation).sqrt();
        let direction = Vec3::new(
            azimuth.sin() * horizontal,
            elevation,
            azimuth.cos() * horizontal,
        );
        let eye = center + direction * (max_dim * 2.0);
        let forward = (center - eye).normalize();
        let right = forward.cross(Vec3::Y).normalize();
        let up = right.cross(forward);
        let focal = (height as f32 * 0.5) / (35.0_f32.to_radians() * 0.5).tan();

        // Fit the framing box, not the frame's vertices, so the view is the same
        // for every frame of a wind animation.
        let mut sx_min = f32::INFINITY;
        let mut sx_max = f32::NEG_INFINITY;
        let mut sy_min = f32::INFINITY;
        let mut sy_max = f32::NEG_INFINITY;
        for index in 0..8 {
            let corner = Vec3::new(
                if index & 1 == 0 {
                    bounds.min.x
                } else {
                    bounds.max.x
                },
                if index & 2 == 0 {
                    bounds.min.y
                } else {
                    bounds.max.y
                },
                if index & 4 == 0 {
                    bounds.min.z
                } else {
                    bounds.max.z
                },
            );
            let Some((x, y)) = project(corner, eye, forward, right, up, focal, orthographic) else {
                continue;
            };
            sx_min = sx_min.min(x);
            sx_max = sx_max.max(x);
            sy_min = sy_min.min(y);
            sy_max = sy_max.max(y);
        }
        let span_x = (sx_max - sx_min).max(1.0);
        let span_y = (sy_max - sy_min).max(1.0);
        let scale = ((width as f32 * 0.88) / span_x).min((height as f32 * 0.88) / span_y);
        let offset_x = width as f32 * 0.5 - (sx_min + sx_max) * 0.5 * scale;
        let offset_y = height as f32 * 0.5 - (sy_min + sy_max) * 0.5 * scale;

        Self {
            eye,
            forward,
            right,
            up,
            focal,
            scale,
            offset_x,
            offset_y,
            near: (max_dim * 0.001).max(0.05),
            far: (max_dim * 10.0).max(100.0),
            width,
            height,
            orthographic,
        }
    }

    /// The clip matrix for this framing. It reproduces the software preview's
    /// projection, including the fit that keeps 88% of the frame around the
    /// tree, so a GPU render lines up with a software render.
    fn view_projection(&self) -> Mat4 {
        let width = self.width.max(1) as f32;
        let height = self.height.max(1) as f32;
        let view = Mat4::look_to_rh(self.eye, self.forward, self.up);
        let sx = 2.0 * self.scale * self.focal / width;
        let sy = 2.0 * self.scale * self.focal / height;
        let ox = 2.0 * self.offset_x / width - 1.0;
        let oy = 1.0 - 2.0 * self.offset_y / height;
        let pz = self.far / (self.near - self.far);
        let pzw = self.far * self.near / (self.near - self.far);
        let projection = Mat4::from_cols(
            Vec4::new(sx, 0.0, 0.0, 0.0),
            Vec4::new(0.0, sy, 0.0, 0.0),
            Vec4::new(-ox, -oy, pz, -1.0),
            Vec4::new(0.0, 0.0, pzw, 0.0),
        );
        projection * view
    }
}

impl Framing {
    /// A camera the caller placed. There is no fit: one meter stays one meter,
    /// so the same camera frames a forest, a close tree or a ground plane.
    fn from_camera(camera: &SoupCamera, width: usize, height: usize) -> Self {
        let width = width.max(1);
        let height = height.max(1);
        let eye = camera.eye;
        let ahead = camera.target - eye;
        let forward = if ahead.length_squared() > 1e-8 {
            ahead.normalize()
        } else {
            -Vec3::Z
        };
        let right = if forward.cross(Vec3::Y).length_squared() > 1e-6 {
            forward.cross(Vec3::Y).normalize()
        } else {
            Vec3::X
        };
        let up = right.cross(forward);
        let focal = (height as f32 * 0.5)
            / (camera.fov_degrees.clamp(10.0, 100.0) * 0.5)
                .to_radians()
                .tan();
        Self {
            eye,
            forward,
            right,
            up,
            focal,
            scale: 1.0,
            offset_x: width as f32 * 0.5,
            offset_y: height as f32 * 0.5,
            near: 0.05,
            far: 4000.0,
            width,
            height,
            orthographic: false,
        }
    }
}

/// Fill a frame with a camera the caller placed. This is how a forest is drawn:
/// every tree is one mesh in one triangle list, so the depth test is shared.
pub fn render_soup(
    triangles: &[SoupTriangle],
    texture: Option<&RgbaImage>,
    width: usize,
    height: usize,
    camera: &SoupCamera,
) -> RgbImage {
    let width = width.max(1);
    let height = height.max(1);
    let list: Vec<Triangle> = triangles.iter().copied().map(Triangle::from).collect();
    let cam = Framing::from_camera(camera, width, height);
    fill(
        &cam,
        &list,
        texture,
        width,
        height,
        crate::tree::look::PreviewLight::default(),
    )
}

/// Draw the same frame as lines, with the same camera and a z-buffer. This is
/// the Wireframe view of a render: every triangle edge is one line.
pub fn render_soup_wire(
    triangles: &[SoupTriangle],
    width: usize,
    height: usize,
    camera: &SoupCamera,
) -> RgbImage {
    let width = width.max(1);
    let height = height.max(1);
    let list: Vec<Triangle> = triangles.iter().copied().map(Triangle::from).collect();
    let cam = Framing::from_camera(camera, width, height);
    stroke(&cam, &list, width, height)
}

fn stroke(cam: &Framing, triangles: &[Triangle], width: usize, height: usize) -> RgbImage {
    let mut pixels = background(width, height, crate::tree::look::LookBackdrop::SkyGradient);
    // A darker floor, so a line on the background still reads.
    for pixel in pixels.chunks_exact_mut(3) {
        for channel in pixel.iter_mut() {
            *channel = (*channel as f32 * 0.55) as u8;
        }
    }
    let mut depth = vec![f32::NEG_INFINITY; width * height];
    let eye = cam.eye;
    let light = Vec3::new(0.45, 0.82, 0.36).normalize();
    let (forward, right, up, focal) = (cam.forward, cam.right, cam.up, cam.focal);
    for triangle in triangles {
        let mut corners = [(0.0f32, 0.0f32, 0.0f32); 3];
        let mut visible = true;
        for (slot, point) in triangle.points.iter().enumerate() {
            match project_with_depth(*point, eye, forward, right, up, focal, false) {
                Some((x, y, z)) => {
                    corners[slot] = (
                        x * cam.scale + cam.offset_x,
                        y * cam.scale + cam.offset_y,
                        z,
                    )
                }
                None => {
                    visible = false;
                    break;
                }
            }
        }
        if !visible {
            continue;
        }
        let normal = (triangle.points[1] - triangle.points[0])
            .cross(triangle.points[2] - triangle.points[0])
            .normalize_or_zero();
        let shade = if triangle.lit {
            0.45 + 0.55 * normal.dot(light).abs()
        } else {
            1.0
        };
        let color = [
            (triangle.color[0] * shade * 1.15).min(1.0),
            (triangle.color[1] * shade * 1.15).min(1.0),
            (triangle.color[2] * shade * 1.15).min(1.0),
        ];
        for edge in 0..3 {
            line(
                &mut pixels,
                &mut depth,
                width,
                height,
                corners[edge],
                corners[(edge + 1) % 3],
                color,
            );
        }
    }
    image_from(pixels, width, height)
}

/// One antialias-free line with a depth test. `depth` is 1/z, so it is linear
/// across the screen and a straight interpolation is exact.
fn line(
    pixels: &mut [u8],
    depth: &mut [f32],
    width: usize,
    height: usize,
    from: (f32, f32, f32),
    to: (f32, f32, f32),
    color: [f32; 3],
) {
    let dx = to.0 - from.0;
    let dy = to.1 - from.1;
    let steps = dx.abs().max(dy.abs()).ceil() as i32;
    if steps <= 0 {
        return;
    }
    let steps = steps.min(8192);
    for step in 0..=steps {
        let t = step as f32 / steps as f32;
        let x = from.0 + dx * t;
        let y = from.1 + dy * t;
        let z = from.2 + (to.2 - from.2) * t;
        let px = x.floor() as i32;
        let py = y.floor() as i32;
        if px < 0 || py < 0 || px >= width as i32 || py >= height as i32 {
            continue;
        }
        let index = py as usize * width + px as usize;
        if z >= depth[index] {
            depth[index] = z;
            let offset = index * 3;
            pixels[offset] = (color[0] * 255.0).clamp(0.0, 255.0) as u8;
            pixels[offset + 1] = (color[1] * 255.0).clamp(0.0, 255.0) as u8;
            pixels[offset + 2] = (color[2] * 255.0).clamp(0.0, 255.0) as u8;
        }
    }
}

/// How many ages the Growth window age strip shows, from 0 to the lifespan.
pub const AGE_PREVIEW_SAMPLES: usize = 6;

/// The sampled ages of the Growth window strip, from 0 to the lifespan: birth,
/// the middle of each stage band up to Mature, and the lifespan (Old). Old is
/// one look, so the strip ends at the lifespan instead of repeating Old.
/// Any other count falls back to evenly spaced ages.
pub fn age_preview_ages(lifespan: f32, growth_rate: f32, count: usize) -> Vec<f32> {
    use crate::tree::growth::{GrowthStage, clamp_growth_rate, clamp_lifespan, stage_age_range};
    let lifespan = clamp_lifespan(lifespan);
    let growth_rate = clamp_growth_rate(growth_rate);
    if count == AGE_PREVIEW_SAMPLES {
        let mut ages = vec![0.0];
        for stage in [
            GrowthStage::Seedling,
            GrowthStage::Sapling,
            GrowthStage::Young,
            GrowthStage::Mature,
        ] {
            let (from, to) = stage_age_range(stage, lifespan, growth_rate);
            ages.push((from + to) * 0.5);
        }
        ages.push(lifespan);
        return ages;
    }
    let count = count.max(2);
    (0..count)
        .map(|index| lifespan * index as f32 / (count - 1) as f32)
        .collect()
}

/// One camera frame that holds every tree given, built from the oldest one.
fn shared_frame<'a>(meshes: impl Iterator<Item = &'a TreeMesh>) -> Option<Bounds> {
    let mut bounds: Option<Bounds> = None;
    for mesh in meshes {
        if mesh.bounds.is_valid() {
            match &mut bounds {
                Some(bounds) => {
                    bounds.add(mesh.bounds.min);
                    bounds.add(mesh.bounds.max);
                }
                None => bounds = Some(mesh.bounds),
            }
        }
    }
    bounds
}

/// Software render of the five growth stages, used by the browser build where
/// the offscreen GPU preview is not available. All five frames share one
/// camera built from the oldest tree, like `gpu::render_stages`.
pub fn render_stages_software(
    params: &crate::model::TreeParams,
    materials: &crate::model::Materials,
    growth: f32,
    size: [u32; 2],
) -> Result<Vec<(crate::tree::growth::GrowthStage, RgbaImage)>, String> {
    use crate::tree::growth::{GrowthStage, stage_params};
    let built: Vec<_> = GrowthStage::ALL
        .iter()
        .map(|&stage| {
            let staged = stage_params(params, stage, 0.0);
            (
                stage,
                crate::tree::generator::generate_level(&staged, 0, growth),
            )
        })
        .collect();
    let bounds = shared_frame(built.iter().map(|(_, mesh)| mesh))
        .ok_or("The tree has no bounds, so it cannot be rendered.")?;
    let mut frames = Vec::with_capacity(built.len());
    for (stage, mesh) in built {
        let rgb =
            render_tree_materials(&mesh, materials, size[0] as usize, size[1] as usize, bounds);
        frames.push((stage, image::DynamicImage::ImageRgb8(rgb).to_rgba8()));
    }
    Ok(frames)
}

/// Software render of the Growth window ages, used by the browser build. All
/// frames share one camera built from the oldest tree, like `gpu::render_ages`.
pub fn render_ages_software(
    params: &crate::model::TreeParams,
    materials: &crate::model::Materials,
    lifespan: f32,
    growth_rate: f32,
    growth: f32,
    size: [u32; 2],
) -> Result<Vec<(f32, RgbaImage)>, String> {
    use crate::tree::growth::{age_to_stage, clamp_growth_rate, clamp_lifespan, stage_params};
    let lifespan = clamp_lifespan(lifespan);
    let growth_rate = clamp_growth_rate(growth_rate);
    let ages = age_preview_ages(lifespan, growth_rate, AGE_PREVIEW_SAMPLES);
    let built: Vec<_> = ages
        .iter()
        .map(|&age| {
            let (stage, blend) = age_to_stage(age, lifespan, growth_rate);
            let staged = stage_params(params, stage, blend);
            (
                age,
                crate::tree::generator::generate_level(&staged, 0, growth),
            )
        })
        .collect();
    let bounds = shared_frame(built.iter().map(|(_, mesh)| mesh))
        .ok_or("The tree has no bounds, so it cannot be rendered.")?;
    let mut frames = Vec::with_capacity(built.len());
    for (age, mesh) in built {
        let rgb =
            render_tree_materials(&mesh, materials, size[0] as usize, size[1] as usize, bounds);
        frames.push((age, image::DynamicImage::ImageRgb8(rgb).to_rgba8()));
    }
    Ok(frames)
}

/// The view-projection matrix of the software preview camera. The headless
/// wgpu renderer uses it to draw the same view of the same tree.
pub fn view_projection(bounds: Bounds, width: usize, height: usize, azimuth_degrees: f32) -> Mat4 {
    Framing::new(bounds, width, height, azimuth_degrees, false).view_projection()
}

/// Screen position of `point`. Perspective divides by the view depth and
/// stores `1/z`; orthographic keeps meters and stores the negated depth so a
/// larger value is closer in both cases.
fn project(
    point: Vec3,
    eye: Vec3,
    forward: Vec3,
    right: Vec3,
    up: Vec3,
    focal: f32,
    orthographic: bool,
) -> Option<(f32, f32)> {
    project_with_depth(point, eye, forward, right, up, focal, orthographic).map(|(x, y, _)| (x, y))
}

fn project_with_depth(
    point: Vec3,
    eye: Vec3,
    forward: Vec3,
    right: Vec3,
    up: Vec3,
    focal: f32,
    orthographic: bool,
) -> Option<(f32, f32, f32)> {
    let d = point - eye;
    let z = d.dot(forward);
    if z <= 0.05 {
        return None;
    }
    if orthographic {
        Some((d.dot(right), -d.dot(up), -z))
    } else {
        Some((d.dot(right) * focal / z, -d.dot(up) * focal / z, 1.0 / z))
    }
}

fn sample(texture: &RgbaImage, uv: Vec2) -> [u8; 4] {
    let (width, height) = texture.dimensions();
    let u = uv.x.rem_euclid(1.0);
    let v = uv.y.rem_euclid(1.0);
    let x = ((u * width as f32) as u32).min(width - 1);
    let y = ((v * height as f32) as u32).min(height - 1);
    texture.get_pixel(x, y).0
}

fn background(width: usize, height: usize, backdrop: crate::tree::look::LookBackdrop) -> Vec<u8> {
    use crate::tree::look::LookBackdrop;
    let mut pixels = vec![0u8; width * height * 3];
    let (top, bottom) = match backdrop {
        LookBackdrop::SkyGradient => ([36.0, 39.0, 44.0], [22.0, 23.0, 26.0]),
        LookBackdrop::StudioNeutral => ([238.0, 237.0, 233.0], [198.0, 199.0, 197.0]),
        LookBackdrop::DarkViewport => ([20.0, 22.0, 26.0], [10.0, 11.0, 13.0]),
    };
    for y in 0..height {
        let t = y as f32 / height as f32;
        let color = [
            (top[0] + (bottom[0] - top[0]) * t) as u8,
            (top[1] + (bottom[1] - top[1]) * t) as u8,
            (top[2] + (bottom[2] - top[2]) * t) as u8,
        ];
        for x in 0..width {
            let i = (y * width + x) * 3;
            pixels[i..i + 3].copy_from_slice(&color);
        }
    }
    pixels
}

fn image_from(pixels: Vec<u8>, width: usize, height: usize) -> RgbImage {
    RgbImage::from_raw(width as u32, height as u32, pixels)
        .unwrap_or_else(|| RgbImage::from_pixel(width as u32, height as u32, Rgb([20, 22, 25])))
}
