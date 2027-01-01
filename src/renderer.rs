//! wgpu viewport renderer.
//!
//! The tree is drawn to an offscreen texture that egui shows as an image. That
//! keeps the whole app in one window and one wgpu device, with a depth buffer
//! and clean resize handling.

use crate::camera::OrbitCamera;
use crate::mesh::{MeshData, TreeMesh};
use crate::model::{Materials, Wind};
use crate::tree::forest::TreeInstance;
use eframe::egui;
use eframe::egui_wgpu::RenderState;
use eframe::wgpu;
use glam::Mat4;
use std::cell::Cell;

/// Same format that `Renderer::register_native_texture` expects.
pub const COLOR_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
pub const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DisplayMode {
    Lit,
    Unlit,
    Wireframe,
    Normals,
    AlphaCutout,
}

impl DisplayMode {
    pub const ALL: [DisplayMode; 5] = [
        DisplayMode::Lit,
        DisplayMode::Unlit,
        DisplayMode::Wireframe,
        DisplayMode::Normals,
        DisplayMode::AlphaCutout,
    ];

    pub fn label(self) -> &'static str {
        match self {
            DisplayMode::Lit => "Lit",
            DisplayMode::Unlit => "Unlit",
            DisplayMode::Wireframe => "Wireframe",
            DisplayMode::Normals => "Normals",
            DisplayMode::AlphaCutout => "Alpha Cutout",
        }
    }

    /// A short name that fits the toolbar button.
    pub fn short_label(self) -> &'static str {
        match self {
            DisplayMode::Lit => "Lit",
            DisplayMode::Unlit => "Unlit",
            DisplayMode::Wireframe => "Wire",
            DisplayMode::Normals => "Nrm",
            DisplayMode::AlphaCutout => "Cut",
        }
    }

    /// The value the shader reads. Wireframe draws lines, so it uses Lit.
    fn code(self) -> f32 {
        match self {
            DisplayMode::Lit | DisplayMode::Wireframe => 0.0,
            DisplayMode::Unlit => 1.0,
            DisplayMode::Normals => 2.0,
            DisplayMode::AlphaCutout => 3.0,
        }
    }
}

#[derive(Clone, Copy)]
pub enum MaterialSlot {
    Bark,
    Leaves,
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct CameraUniform {
    view_proj: [[f32; 4]; 4],
    /// xyz sun direction, w light on/off.
    light_dir: [f32; 4],
    /// rgb sun colour times intensity, w sun softness.
    sun: [f32; 4],
    /// rgb ambient colour times intensity, w sky brightness.
    ambient: [f32; 4],
    /// rgb ground bounce colour, w shadow strength.
    bounce: [f32; 4],
    /// rgb fog colour, w fog density.
    fog: [f32; 4],
    /// x exposure multiplier, y contrast, z gamma, w saturation.
    tone: [f32; 4],
    /// rgb sky zenith, w backdrop code.
    sky_top: [f32; 4],
    /// rgb sky horizon, w shadow softness.
    sky_horizon: [f32; 4],
    /// xyz camera position, w light shafts strength (0..1).
    camera_pos: [f32; 4],
    /// The view ray for screen ndc (0, 0), the ray step per unit ndc.x and the
    /// ray step per unit ndc.y, so the sky gradient follows the real horizon.
    sky_ray: [[f32; 4]; 3],
    /// x light shaft strength (0..1), y beam length in metres, z beam width
    /// in metres, w unused.
    shaft: [f32; 4],
    /// rgb light shaft beam colour, w unused.
    shaft_colour: [f32; 4],
    /// World space to the sun's shadow clip space (an orthographic box fitted
    /// around the visible part of the scene).
    light_view_proj: [[f32; 4]; 4],
    /// x shadow strength (0..1), y shadow softness (0..1), z one shadow map
    /// texel in UV, w 1 when the shadow map holds this frame's casters.
    shadow: [f32; 4],
    /// x fog base height, y height falloff metres, z fog distance metres.
    fog_shape: [f32; 4],
}

/// Side of the square sun shadow map, in texels. The map stores linear light
/// depth in the red and green channels of an 8-bit colour target, so the same
/// pass works on the desktop Vulkan build and the browser WebGL2 build.
const SHADOW_SIZE: u32 = 2048;

/// The one full-screen pass that darkens the crevices. `texel` is one pixel
/// in UV space, so the shader can reach its neighbours in pixels.
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
struct AoUniform {
    texel: [f32; 2],
    radius: f32,
    strength: f32,
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct MaterialUniform {
    color: [f32; 4],
    /// x is the tiling, y the atlas cell (-1 for the whole image), z the
    /// display mode, w is the gloss of the bark or the cutout of the leaves.
    params: [f32; 4],
    /// x is the Subsurface slot, y the Height slot, z the Two-sided tick, and
    /// w is 1 when the texture is already shaded, as a baked billboard is.
    extra: [f32; 4],
    /// The back material: rgb is its colour, w is 1 when it is its own colour.
    back: [f32; 4],
    /// A free rectangle of the atlas: xy is its corner, zw its size. A zero
    /// size means the shader uses the atlas cell or the whole image.
    uv_rect: [f32; 4],
    /// x is the leaf normal map strength, y the roughness map strength, z the
    /// snow or frost amount on upward-facing surfaces.
    maps: [f32; 4],
    /// The node shader look: x is 1 when a graph is active, y the noise
    /// strength, z the noise scale, w the gradient strength.
    shader_a: [f32; 4],
    /// x is the graph roughness, y its translucency, z its normal strength,
    /// w the gradient mode.
    shader_b: [f32; 4],
    /// rgb is the graph's secondary colour, w is unused.
    shader_tint: [f32; 4],
    /// rgb is the snow colour, w the snow cover multiplier.
    snow_tint: [f32; 4],
    /// x is the procedural surface detail: 1 for bark and rock, 0 for leaves
    /// and cards. y and z are spare.
    detail: [f32; 4],
    /// Leaves: x vein depth, y hue variance. Bark: x bark depth, y bark type
    /// (0 plates, 1 vertical fissures, 2 horizontal rings).
    surface: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct GpuVertex {
    position: [f32; 3],
    normal: [f32; 3],
    uv: [f32; 2],
    color: [f32; 3],
    /// (sway weight, phase in radians, sway response, flutter response).
    wind_a: [f32; 4],
    /// (pivot x, pivot y, pivot z, trunk weight).
    wind_b: [f32; 4],
    /// 1 for a leaf card or billboard card, 0 for bark and roots.
    leaf: f32,
    /// Sun and sky reaching this vertex, 0 to 1. 1 is fully lit; lower values
    /// sit inside the crown shade. A negative value marks a bloom petal (the
    /// leaf shader then uses the vertex colour as the petal colour directly).
    shade: f32,
}

/// One tree's instance data in a GPU instance buffer: the transform rows with
/// the translation in `w`, the tint with the wind seed phase in `w`, and the
/// ground place (x, z metres, seed phase in turns, signed LOD crossfade
/// weight: 1.0 outside a fade band).
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct GpuInstance {
    rows: [[f32; 4]; 3],
    tint_seed: [f32; 4],
    place: [f32; 4],
    /// (height scale, width scale, twist over the full height in radians,
    /// lean of the top along x as a fraction of the height).
    shape: [f32; 4],
    /// (lean along z, lump amplitude, lump frequency, reference height).
    shape2: [f32; 4],
}

impl GpuInstance {
    /// The instance data of one placed tree: its transform, its colour tint,
    /// its wind phase (seed offset and ground position for the gust) and its
    /// own shape variation.
    pub fn from_tree(instance: &TreeInstance, height: f32) -> Self {
        let rotation =
            if instance.tilt_degrees[0].abs() > 1e-6 || instance.tilt_degrees[1].abs() > 1e-6 {
                glam::Quat::from_rotation_y(instance.rotation_degrees.to_radians())
                    * glam::Quat::from_rotation_x(instance.tilt_degrees[0].to_radians())
                    * glam::Quat::from_rotation_z(instance.tilt_degrees[1].to_radians())
            } else {
                glam::Quat::from_rotation_y(instance.rotation_degrees.to_radians())
            };
        let m = glam::Mat3::from_quat(rotation) * instance.scale;
        let origin = instance.origin();
        let seed_phase = (instance.seed_offset % 997) as f32 / 997.0;
        let (mut shape, shape2) = shape_for(instance.seed_offset, instance.index, height);
        // Soil lowers a tree's height and narrows its crown a little. The
        // viewport shares one mesh per group, so leaf thinning is baked into
        // the per-tree LOD meshes, exports, previews and billboards, while the
        // instanced viewport shows the smaller crown.
        let soil_height = if instance.soil_height.is_finite() {
            instance.soil_height.clamp(0.2, 1.2)
        } else {
            1.0
        };
        let soil_leaf = if instance.soil_leaf.is_finite() {
            instance.soil_leaf.clamp(0.2, 1.0)
        } else {
            1.0
        };
        shape[0] *= soil_height;
        shape[1] *= (0.15 + 0.35 * soil_height + 0.5 * soil_leaf).clamp(0.3, 1.0);
        Self {
            rows: [
                [m.x_axis.x, m.y_axis.x, m.z_axis.x, origin.x],
                [m.x_axis.y, m.y_axis.y, m.z_axis.y, origin.y],
                [m.x_axis.z, m.y_axis.z, m.z_axis.z, origin.z],
            ],
            tint_seed: [
                instance.tint[0],
                instance.tint[1],
                instance.tint[2],
                seed_phase,
            ],
            place: [instance.position[0], instance.position[1], seed_phase, 1.0],
            shape,
            shape2,
        }
    }

    /// Set the signed LOD crossfade weight in the unused place slot: positive
    /// keeps pixels where the dissolve noise is below the weight, negative
    /// keeps pixels where it is above `1 - |weight|`, 1 draws whole. No
    /// instance size changes, so the buffer layout stays as it was.
    pub fn with_fade(mut self, fade: f32) -> Self {
        self.place[3] = if fade.is_finite() {
            fade.clamp(-1.0, 1.0)
        } else {
            1.0
        };
        self
    }

    /// The instance data of the single tree in the viewport: identity
    /// transform, white tint, the tree's own seed phase and no shape
    /// variation, so the GPU pose matches the CPU reference pose exactly.
    /// The seed is the u64 tree seed; only its phase in 997 steps matters
    /// here, matching `WindPlace::from_seed`.
    pub fn single(seed: u64, height: f32) -> Self {
        let seed_phase = (seed % 997) as f32 / 997.0;
        Self {
            rows: [
                [1.0, 0.0, 0.0, 0.0],
                [0.0, 1.0, 0.0, 0.0],
                [0.0, 0.0, 1.0, 0.0],
            ],
            tint_seed: [1.0, 1.0, 1.0, seed_phase],
            place: [0.0, 0.0, seed_phase, 1.0],
            shape: [1.0, 1.0, 0.0, 0.0],
            shape2: [0.0, 0.0, 0.0, height.max(0.25)],
        }
    }
}

/// A stable pseudo random value in `[0, 1)` from the tree's seed offset, its
/// index and a salt.
fn shape_unit(seed_offset: u64, index: u32, salt: u32) -> f32 {
    let mut x = (seed_offset as u32)
        .wrapping_mul(0x9E37_79B9)
        .wrapping_add((seed_offset >> 32) as u32)
        .wrapping_add(index.wrapping_mul(0x85EB_CA6B))
        .wrapping_add(salt.wrapping_mul(0xC2B2_AE35));
    x ^= x >> 16;
    x = x.wrapping_mul(0x7FEB_352D);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846C_A68B);
    x ^= x >> 16;
    (x >> 8) as f32 / 16_777_216.0
}

/// The per-tree shape variation baked into instance data: height and width
/// scale, a gentle twist along the trunk, a lean at the top and a lump that
/// varies the branch spread. Each tree of a species and LOD gets its own
/// values, so the shared mesh still reads as many different plants.
fn shape_for(seed_offset: u64, index: u32, height: f32) -> ([f32; 4], [f32; 4]) {
    let height_scale = 0.86 + 0.30 * shape_unit(seed_offset, index, 1);
    let width_scale = 0.86 + 0.28 * shape_unit(seed_offset, index, 2);
    let twist = (shape_unit(seed_offset, index, 3) - 0.5) * 0.8;
    let lean_x = (shape_unit(seed_offset, index, 4) - 0.5) * 0.12;
    let lean_z = (shape_unit(seed_offset, index, 5) - 0.5) * 0.12;
    let lump = (shape_unit(seed_offset, index, 6) - 0.5) * 0.16;
    let lump_freq = 2.5 + 3.5 * shape_unit(seed_offset, index, 7);
    (
        [height_scale, width_scale, twist, lean_x],
        [lean_z, lump, lump_freq, height.max(0.25)],
    )
}

/// The forest wind settings the instanced vertex shader reads: direction on
/// the ground plane, strength, trunk and flutter multipliers, gust terms and
/// the clock. Written once per frame, never per tree.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct ForestWindUniform {
    /// (direction x, direction z, strength, trunk strength).
    a: [f32; 4],
    /// (gust amount, flutter strength, travelling gust strength, gust length).
    b: [f32; 4],
    /// (gust speed, time, wind speed, gust scale).
    c: [f32; 4],
    /// Season blend carried in the same uniform as the wind. rgb fields are
    /// effective sRGB colours; the alpha of the leaf rows is the season leaf
    /// density and the alpha of the bark rows the snow amount.
    s_leaf_from: [f32; 4],
    s_leaf_to: [f32; 4],
    s_bark_from: [f32; 4],
    s_bark_to: [f32; 4],
    /// x: 0..1 amount, y: 1 when the blend overrides the material colours,
    /// snow and leaf density, zw: spare.
    s_blend: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct GridVertex {
    position: [f32; 3],
    color: [f32; 4],
}

struct GpuMesh {
    vertices: wgpu::Buffer,
    vertex_count: u32,
    indices: wgpu::Buffer,
    index_count: u32,
    lines: wgpu::Buffer,
    line_count: u32,
}

struct MaterialGpu {
    uniform: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    texture: wgpu::Texture,
    normal: wgpu::Texture,
    rough: wgpu::Texture,
}

/// One instanced draw group of a forest: a species at one LOD (or one
/// billboard view), its shared mesh, its materials and one instance buffer
/// holding every tree of the group. All copies of the group draw in one
/// instanced call per material part, with the tree transform, tint and wind
/// phase in the instance data.
#[derive(Clone)]
pub struct ForestGroup {
    pub name: String,
    /// Rest-pose bark with the roots merged in.
    pub bark: MeshData,
    pub leaves: MeshData,
    pub cards: MeshData,
    pub materials: Materials,
    pub card_texture: Option<image::RgbaImage>,
    /// One entry per tree: transform, tint and wind place.
    pub instances: Vec<TreeInstance>,
    /// Parallel to `instances`: signed LOD crossfade weight of each tree, 1.0
    /// (or shorter than `instances`) for a tree drawn whole.
    pub fades: Vec<f32>,
}

impl ForestGroup {
    /// Draw calls this group costs: bark (with roots), leaves, or cards.
    pub fn draw_calls(&self) -> u32 {
        u32::from(!self.bark.is_empty())
            + u32::from(!self.leaves.is_empty())
            + u32::from(!self.cards.is_empty())
    }
}

struct GpuForestGroup {
    name: String,
    bark: MaterialGpu,
    leaves: MaterialGpu,
    cards: MaterialGpu,
    bark_mesh: Option<GpuMesh>,
    leaf_mesh: Option<GpuMesh>,
    card_mesh: Option<GpuMesh>,
    instance_buffer: wgpu::Buffer,
    instance_count: u32,
    materials: Materials,
    /// The tree instances the buffer was last filled from, so a fade-only
    /// update can tell whether the buffer needs a rewrite.
    instances: Vec<TreeInstance>,
    /// Parallel to `instances`: the signed LOD crossfade weights in the buffer.
    fades: Vec<f32>,
    /// The reference height of the group's mesh, passed to each instance.
    height: f32,
    /// The seed of a single-tree group.
    seed: u64,
    /// True for the single tree's groups, which always hold one instance.
    single: bool,
}

/// The one instance of a single-tree group: identity transform, white tint,
/// the tree's own seed and no shape variation, so the GPU pose matches the CPU
/// reference pose exactly.
fn single_instance(seed: u64) -> TreeInstance {
    TreeInstance {
        index: 0,
        position: [0.0, 0.0],
        ground_height: 0.0,
        rotation_degrees: 0.0,
        scale: 1.0,
        seed_offset: seed,
        species: 0,
        tint: [1.0; 3],
        tilt_degrees: [0.0; 2],
        shade: 0.0,
        survival: 1.0,
        competition_speed: 1.0,
        soil_height: 1.0,
        soil_leaf: 1.0,
        age: None,
    }
}

// GPU state for the 3D viewport.

/// What the renderer draws behind the tree.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Backdrop {
    /// Gradient sky and ground grid, as in the app.
    Viewport,
    /// Gradient sky only, for a clean still.
    Scene,
    /// No backdrop and a transparent clear, so the image keeps its alpha.
    Transparent,
}

/// Pipelines, buffers and materials for one tree. This needs only a wgpu
/// device and queue, so the app viewport and the headless renderer share it.
pub struct SceneRenderer {
    bark_pipeline: wgpu::RenderPipeline,
    leaf_pipeline: wgpu::RenderPipeline,
    line_pipeline: wgpu::RenderPipeline,
    /// Instanced pipelines for the forest: the vertex shader reads the
    /// instance buffer and bends each tree on the GPU.
    bark_instanced_pipeline: wgpu::RenderPipeline,
    leaf_instanced_pipeline: wgpu::RenderPipeline,
    line_instanced_pipeline: wgpu::RenderPipeline,
    grid_pipeline: wgpu::RenderPipeline,
    ground_pipeline: wgpu::RenderPipeline,
    ground: wgpu::Buffer,
    /// The soft ground shadow mesh. Written each frame when the shadow is on.
    shadow: wgpu::Buffer,
    /// Triangle pipeline for the soft shadow: alpha blended, no depth write.
    shadow_pipeline: wgpu::RenderPipeline,
    sky_pipeline: wgpu::RenderPipeline,
    shaft_pipeline: wgpu::RenderPipeline,
    /// The sun's shadow map pass: depth-only casters written as linear light
    /// depth into a colour target, so desktop and browser can both sample it.
    shadow_bark_pipeline: wgpu::RenderPipeline,
    shadow_bark_instanced_pipeline: wgpu::RenderPipeline,
    shadow_leaf_pipeline: wgpu::RenderPipeline,
    shadow_leaf_instanced_pipeline: wgpu::RenderPipeline,
    shadow_view: wgpu::TextureView,
    shadow_depth_view: wgpu::TextureView,
    /// The depth-based ambient occlusion pass, and its uniform buffer.
    ao_pipeline: wgpu::RenderPipeline,
    ao_layout: wgpu::BindGroupLayout,
    ao_uniform: wgpu::Buffer,

    camera_buffer: wgpu::Buffer,
    /// The forest wind uniform (group 0, binding 1).
    forest_wind: wgpu::Buffer,
    /// The wind and season blend values last written into that uniform.
    wind_uniform: ForestWindUniform,
    /// The season blend last written into the wind uniform.
    season_blend: crate::tree::season::SeasonBlend,
    /// The lighting and look written into the camera uniform each frame.
    look: crate::tree::look::Look,
    /// The wind clock last written to the instanced shader, in seconds.
    wind_time: Cell<f32>,
    camera_bind_group: wgpu::BindGroup,
    /// The camera and wind bindings without the shadow map. The shadow pass
    /// binds this one, because the shadow map is its render target and cannot
    /// also be sampled in the same pass.
    shadow_bind_group: wgpu::BindGroup,
    material_layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,

    bark: MaterialGpu,
    leaves: MaterialGpu,
    /// The billboard cards of a forest. They sample the baked image, so they
    /// get a material and a mesh of their own.
    cards: MaterialGpu,
    wire: MaterialGpu,
    /// White materials for the ground props: the grass and rock colours live
    /// in the vertex colours of their meshes.
    prop_rocks: MaterialGpu,
    prop_grass: MaterialGpu,

    bark_mesh: Option<GpuMesh>,
    root_mesh: Option<GpuMesh>,
    leaf_mesh: Option<GpuMesh>,
    card_mesh: Option<GpuMesh>,
    prop_rock_mesh: Option<GpuMesh>,
    prop_grass_mesh: Option<GpuMesh>,
    /// One instanced group per species and LOD of the current forest. Empty
    /// draws the single tree.
    forest_groups: Vec<GpuForestGroup>,
    /// The single tree in the viewport, drawn through the same instanced
    /// wind shader as the forest. None keeps the non-instanced path.
    single_group: Option<GpuForestGroup>,
    /// The neighbouring LOD of the single tree while the viewport is inside a
    /// crossfade band: the same instanced path with the partner weight.
    single_fade_group: Option<GpuForestGroup>,
    /// The layout shared by every material pipeline, kept so the debug
    /// readback pipeline can use the same bind groups.
    material_pipeline_layout: wgpu::PipelineLayout,
    /// Draw calls issued by the last frame.
    draw_calls: Cell<u32>,

    grid: wgpu::Buffer,
    /// The grid in world space, before the frustum clip of each frame.
    grid_lines: Vec<GridVertex>,
    /// The heightfield wire grid of a forest, when one is shown.
    terrain: wgpu::Buffer,
    terrain_lines: Vec<GridVertex>,
}

/// GPU state for the 3D viewport: the shared scene renderer plus the egui
/// texture that shows it.
/// Supersampling factor of the viewport image.
const VIEWPORT_SSAA: u32 = 2;

pub struct Viewport {
    size: [u32; 2],
    texture_id: Option<egui::TextureId>,
    color_view: wgpu::TextureView,
    depth_view: wgpu::TextureView,
    renderer: SceneRenderer,
}

impl SceneRenderer {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
        let device = &device;
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("grove shader"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });

        let camera_layout = layout(
            device,
            "camera layout",
            &[
                uniform_entry(0, wgpu::ShaderStages::VERTEX_FRAGMENT),
                // The forest wind and season blend settings: the vertex
                // shader sways the trees, the fragment shader mixes leaf
                // colour, leaf drop and snow from the same uniform.
                uniform_entry(1, wgpu::ShaderStages::VERTEX_FRAGMENT),
                // The sun shadow map, read with textureLoad in the mesh, leaf,
                // ground and shaft shaders. A plain float texture works on the
                // browser WebGL2 backend, where depth textures cannot be read.
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
            ],
        );
        let material_layout = layout(
            device,
            "material layout",
            &[
                // The vertex shader also reads the material: snow grows the
                // mesh along its normals before the vertex is placed.
                uniform_entry(0, wgpu::ShaderStages::VERTEX_FRAGMENT),
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 4,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
            ],
        );

        let camera_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("camera uniform"),
            size: std::mem::size_of::<CameraUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        // The AO pass reads the depth buffer the scene pass wrote.
        let ao_layout = layout(
            device,
            "ao layout",
            &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Depth,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                uniform_entry(1, wgpu::ShaderStages::FRAGMENT),
            ],
        );
        let ao_uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("ao uniform"),
            size: std::mem::size_of::<AoUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let ao_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("ao pipeline layout"),
            bind_group_layouts: &[Some(&ao_layout)],
            immediate_size: 0,
        });

        let forest_wind = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("forest wind uniform"),
            size: std::mem::size_of::<ForestWindUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        // The sun shadow map: a colour target holding packed linear light
        // depth, with its own depth attachment so the casters sort correctly.
        let shadow_texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("sun shadow map"),
            size: wgpu::Extent3d {
                width: SHADOW_SIZE,
                height: SHADOW_SIZE,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: COLOR_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let shadow_view = shadow_texture.create_view(&wgpu::TextureViewDescriptor::default());
        let shadow_depth_texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("sun shadow depth"),
            size: wgpu::Extent3d {
                width: SHADOW_SIZE,
                height: SHADOW_SIZE,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: DEPTH_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let shadow_depth_view =
            shadow_depth_texture.create_view(&wgpu::TextureViewDescriptor::default());
        // The shadow pass binds the same camera layout with a tiny stand-in
        // texture at binding 2: the real shadow map is that pass's render
        // target and cannot be bound as a sampled texture at the same time.
        let (shadow_stand_in, shadow_stand_in_view) = white_texture(device, queue);
        let shadow_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("shadow pass bind group"),
            layout: &camera_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: camera_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: forest_wind.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&shadow_stand_in_view),
                },
            ],
        });
        let _ = &shadow_stand_in;
        let camera_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("camera bind group"),
            layout: &camera_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: camera_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: forest_wind.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&shadow_view),
                },
            ],
        });

        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("grove sampler"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            address_mode_w: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Nearest,
            ..Default::default()
        });
        let material_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("mesh pipeline layout"),
                bind_group_layouts: &[Some(&camera_layout), Some(&material_layout)],
                immediate_size: 0,
            });
        let camera_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("camera pipeline layout"),
                bind_group_layouts: &[Some(&camera_layout)],
                immediate_size: 0,
            });

        let vertex_layout = wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<GpuVertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &[
                wgpu::VertexAttribute {
                    format: wgpu::VertexFormat::Float32x3,
                    offset: 0,
                    shader_location: 0,
                },
                wgpu::VertexAttribute {
                    format: wgpu::VertexFormat::Float32x3,
                    offset: 12,
                    shader_location: 1,
                },
                wgpu::VertexAttribute {
                    format: wgpu::VertexFormat::Float32x2,
                    offset: 24,
                    shader_location: 2,
                },
                wgpu::VertexAttribute {
                    format: wgpu::VertexFormat::Float32x3,
                    offset: 32,
                    shader_location: 3,
                },
                wgpu::VertexAttribute {
                    format: wgpu::VertexFormat::Float32x4,
                    offset: 44,
                    shader_location: 4,
                },
                wgpu::VertexAttribute {
                    format: wgpu::VertexFormat::Float32x4,
                    offset: 60,
                    shader_location: 5,
                },
                wgpu::VertexAttribute {
                    format: wgpu::VertexFormat::Float32,
                    offset: 76,
                    shader_location: 6,
                },
                wgpu::VertexAttribute {
                    format: wgpu::VertexFormat::Float32,
                    offset: 80,
                    shader_location: 14,
                },
            ],
        };
        let instance_layout = wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<GpuInstance>() as u64,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &[
                wgpu::VertexAttribute {
                    format: wgpu::VertexFormat::Float32x4,
                    offset: 0,
                    shader_location: 7,
                },
                wgpu::VertexAttribute {
                    format: wgpu::VertexFormat::Float32x4,
                    offset: 16,
                    shader_location: 8,
                },
                wgpu::VertexAttribute {
                    format: wgpu::VertexFormat::Float32x4,
                    offset: 32,
                    shader_location: 9,
                },
                wgpu::VertexAttribute {
                    format: wgpu::VertexFormat::Float32x4,
                    offset: 48,
                    shader_location: 10,
                },
                wgpu::VertexAttribute {
                    format: wgpu::VertexFormat::Float32x4,
                    offset: 64,
                    shader_location: 11,
                },
                wgpu::VertexAttribute {
                    format: wgpu::VertexFormat::Float32x4,
                    offset: 80,
                    shader_location: 12,
                },
                wgpu::VertexAttribute {
                    format: wgpu::VertexFormat::Float32x4,
                    offset: 96,
                    shader_location: 13,
                },
            ],
        };

        let depth_state = wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: Some(true),
            depth_compare: Some(wgpu::CompareFunction::Less),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        };
        let blend = Some(wgpu::BlendState::ALPHA_BLENDING);

        let mesh_pipeline =
            |cull: Option<wgpu::Face>, entry: &str, label: &str, instanced: bool| {
                let buffers = if instanced {
                    vec![Some(vertex_layout.clone()), Some(instance_layout.clone())]
                } else {
                    vec![Some(vertex_layout.clone())]
                };
                device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                    label: Some(label),
                    layout: Some(&material_pipeline_layout),
                    vertex: wgpu::VertexState {
                        module: &shader,
                        entry_point: Some(if instanced {
                            "mesh_instanced_vs"
                        } else {
                            "mesh_vs"
                        }),
                        compilation_options: Default::default(),
                        buffers: &buffers,
                    },
                    fragment: Some(wgpu::FragmentState {
                        module: &shader,
                        entry_point: Some(entry),
                        compilation_options: Default::default(),
                        targets: &[Some(wgpu::ColorTargetState {
                            format: COLOR_FORMAT,
                            blend: None,
                            write_mask: wgpu::ColorWrites::ALL,
                        })],
                    }),
                    primitive: wgpu::PrimitiveState {
                        topology: wgpu::PrimitiveTopology::TriangleList,
                        cull_mode: cull,
                        front_face: wgpu::FrontFace::Ccw,
                        ..Default::default()
                    },
                    depth_stencil: Some(depth_state.clone()),
                    multisample: wgpu::MultisampleState::default(),
                    multiview_mask: None,
                    cache: None,
                })
            };

        let bark_pipeline =
            mesh_pipeline(Some(wgpu::Face::Back), "mesh_fs", "bark pipeline", false);
        let leaf_pipeline = mesh_pipeline(None, "leaf_fs", "leaf pipeline", false);
        let bark_instanced_pipeline = mesh_pipeline(
            Some(wgpu::Face::Back),
            "mesh_fs",
            "instanced bark pipeline",
            true,
        );
        let leaf_instanced_pipeline =
            mesh_pipeline(None, "leaf_fs", "instanced leaf pipeline", true);

        let line_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("wireframe pipeline"),
            layout: Some(&material_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("mesh_vs"),
                compilation_options: Default::default(),
                buffers: &[Some(vertex_layout.clone())],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("line_fs"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: COLOR_FORMAT,
                    blend,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::LineList,
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                depth_write_enabled: Some(true),
                ..depth_state.clone()
            }),
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });
        let line_instanced_pipeline =
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("instanced wireframe pipeline"),
                layout: Some(&material_pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("mesh_instanced_vs"),
                    compilation_options: Default::default(),
                    buffers: &[Some(vertex_layout.clone()), Some(instance_layout.clone())],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some("line_fs"),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: COLOR_FORMAT,
                        blend,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::LineList,
                    cull_mode: None,
                    ..Default::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    depth_write_enabled: Some(true),
                    ..depth_state.clone()
                }),
                multisample: wgpu::MultisampleState::default(),
                multiview_mask: None,
                cache: None,
            });

        let grid_layout = wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<GridVertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &[
                wgpu::VertexAttribute {
                    format: wgpu::VertexFormat::Float32x3,
                    offset: 0,
                    shader_location: 0,
                },
                wgpu::VertexAttribute {
                    format: wgpu::VertexFormat::Float32x4,
                    offset: 12,
                    shader_location: 1,
                },
            ],
        };

        let grid_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("grid pipeline"),
            layout: Some(&camera_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("grid_vs"),
                compilation_options: Default::default(),
                buffers: &[Some(grid_layout.clone())],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("grid_fs"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: COLOR_FORMAT,
                    blend,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::LineList,
                ..Default::default()
            },
            // The grid is a backdrop: it must never hide the tree, so it tests
            // depth but does not write it.
            depth_stencil: Some(wgpu::DepthStencilState {
                depth_write_enabled: Some(false),
                ..depth_state.clone()
            }),
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });

        let ground_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("ground pipeline"),
            layout: Some(&camera_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("ground_vs"),
                compilation_options: Default::default(),
                buffers: &[Some(grid_layout.clone())],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("ground_fs"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: COLOR_FORMAT,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                depth_write_enabled: Some(true),
                ..depth_state.clone()
            }),
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });

        let sky_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("sky pipeline"),
            layout: Some(&camera_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("sky_vs"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("sky_fs"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: COLOR_FORMAT,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::Always),
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });

        // The volumetric sun shafts: an additive full-screen pass with no
        // depth attachment, so it works the same on desktop and in the
        // browser (which has no depth texture for post passes).
        // Standard alpha blend: a beam pixel mixes the warm beam colour over
        // the scene, so the beam reads as bright air both against dark foliage
        // and against the pale sky, and never blows the sky out.
        let shaft_blend = wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::SrcAlpha,
                dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                operation: wgpu::BlendOperation::Add,
            },
            alpha: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::Zero,
                dst_factor: wgpu::BlendFactor::One,
                operation: wgpu::BlendOperation::Add,
            },
        };
        let shaft_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("light shaft pipeline"),
            layout: Some(&camera_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("sky_vs"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("shaft_fs"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: COLOR_FORMAT,
                    blend: Some(shaft_blend),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });

        // The sun shadow map pipelines: the same vertex shaders (instanced and
        // single) driven by the light matrix, with a fragment shader that packs
        // the light-space depth. No material bind group, so they share the
        // camera layout.
        let shadow_mesh_pipeline = |cull: Option<wgpu::Face>, label: &str, instanced: bool| {
            let buffers = if instanced {
                vec![Some(vertex_layout.clone()), Some(instance_layout.clone())]
            } else {
                vec![Some(vertex_layout.clone())]
            };
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&camera_pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some(if instanced {
                        "shadow_instanced_vs"
                    } else {
                        "shadow_vs"
                    }),
                    compilation_options: Default::default(),
                    buffers: &buffers,
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some("shadow_fs"),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: COLOR_FORMAT,
                        blend: None,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleList,
                    cull_mode: cull,
                    front_face: wgpu::FrontFace::Ccw,
                    ..Default::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH_FORMAT,
                    depth_write_enabled: Some(true),
                    depth_compare: Some(wgpu::CompareFunction::Less),
                    stencil: wgpu::StencilState::default(),
                    // A small bias keeps the lit faces out of their own
                    // shadow at grazing sun angles.
                    bias: wgpu::DepthBiasState {
                        constant: 2,
                        slope_scale: 2.0,
                        clamp: 0.0,
                    },
                }),
                multisample: wgpu::MultisampleState::default(),
                multiview_mask: None,
                cache: None,
            })
        };
        let shadow_bark_pipeline =
            shadow_mesh_pipeline(Some(wgpu::Face::Back), "sun shadow bark", false);
        let shadow_bark_instanced_pipeline =
            shadow_mesh_pipeline(Some(wgpu::Face::Back), "sun shadow bark instanced", true);
        let shadow_leaf_pipeline = shadow_mesh_pipeline(None, "sun shadow leaf", false);
        let shadow_leaf_instanced_pipeline =
            shadow_mesh_pipeline(None, "sun shadow leaf instanced", true);

        let shadow_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("soft shadow pipeline"),
            layout: Some(&camera_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("grid_vs"),
                compilation_options: Default::default(),
                buffers: &[Some(grid_layout.clone())],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("grid_fs"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: COLOR_FORMAT,
                    blend,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                cull_mode: None,
                ..Default::default()
            },
            // The shadow lies on the ground: it tests depth but writes none.
            depth_stencil: Some(wgpu::DepthStencilState {
                depth_write_enabled: Some(false),
                ..depth_state.clone()
            }),
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });

        let ao_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("ao pipeline"),
            layout: Some(&ao_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("ao_vs"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                // WebGL2 GLSL cannot load a depth texture in a shader, so the
                // browser build uses a no-op AO pass and keeps the scene lit.
                entry_point: Some(if cfg!(target_arch = "wasm32") {
                    "ao_off_fs"
                } else {
                    "ao_fs"
                }),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: COLOR_FORMAT,
                    // Multiply: the pass writes a shade factor, not a colour.
                    blend: Some(wgpu::BlendState {
                        color: wgpu::BlendComponent {
                            src_factor: wgpu::BlendFactor::Dst,
                            dst_factor: wgpu::BlendFactor::Zero,
                            operation: wgpu::BlendOperation::Add,
                        },
                        alpha: wgpu::BlendComponent {
                            src_factor: wgpu::BlendFactor::Zero,
                            dst_factor: wgpu::BlendFactor::One,
                            operation: wgpu::BlendOperation::Add,
                        },
                    }),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState::default(),
            // The pass has no depth attachment of its own.
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });

        let grid_data = grid_vertices(20, 1.0);
        let shadow = create_buffer(
            device,
            queue,
            "ground shadow",
            bytemuck::cast_slice(&vec![
                GridVertex {
                    position: [0.0, 0.0, 0.0],
                    color: [0.0, 0.0, 0.0, 0.0],
                };
                1536
            ]),
            wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        );
        let grid = create_buffer(
            device,
            queue,
            "ground grid",
            bytemuck::cast_slice(&grid_data),
            wgpu::BufferUsages::VERTEX,
        );
        // The soil floor: one large quad a hair below the grid and shadow.
        let floor_half = 600.0f32;
        let floor_y = -0.02f32;
        let floor_colour = [1.0, 1.0, 1.0, 1.0];
        let floor_corner = |x: f32, z: f32| GridVertex {
            position: [x, floor_y, z],
            color: floor_colour,
        };
        let floor_data = [
            floor_corner(-floor_half, -floor_half),
            floor_corner(floor_half, -floor_half),
            floor_corner(floor_half, floor_half),
            floor_corner(-floor_half, -floor_half),
            floor_corner(floor_half, floor_half),
            floor_corner(-floor_half, floor_half),
        ];
        let ground = create_buffer(
            device,
            queue,
            "ground floor",
            bytemuck::cast_slice(&floor_data),
            wgpu::BufferUsages::VERTEX,
        );
        let terrain = create_buffer(
            device,
            queue,
            "terrain grid",
            &[],
            wgpu::BufferUsages::VERTEX,
        );

        let bark = MaterialGpu::new(device, queue, &material_layout, &sampler);
        let leaves = MaterialGpu::new(device, queue, &material_layout, &sampler);
        let cards = MaterialGpu::new(device, queue, &material_layout, &sampler);
        let wire = MaterialGpu::new(device, queue, &material_layout, &sampler);
        let prop_rocks = MaterialGpu::new(device, queue, &material_layout, &sampler);
        let prop_grass = MaterialGpu::new(device, queue, &material_layout, &sampler);

        Self {
            bark_pipeline,
            leaf_pipeline,
            line_pipeline,
            bark_instanced_pipeline,
            leaf_instanced_pipeline,
            line_instanced_pipeline,
            grid_pipeline,
            ground_pipeline,
            ground,
            shadow,
            shadow_pipeline,
            sky_pipeline,
            shaft_pipeline,
            shadow_bark_pipeline,
            shadow_bark_instanced_pipeline,
            shadow_leaf_pipeline,
            shadow_leaf_instanced_pipeline,
            shadow_view,
            shadow_depth_view,
            ao_pipeline,
            ao_layout,
            ao_uniform,
            camera_buffer,
            forest_wind,
            wind_uniform: ForestWindUniform {
                a: [0.0; 4],
                b: [0.0; 4],
                c: [0.0; 4],
                s_leaf_from: [1.0, 1.0, 1.0, 1.0],
                s_leaf_to: [1.0, 1.0, 1.0, 1.0],
                s_bark_from: [1.0, 1.0, 1.0, 0.0],
                s_bark_to: [1.0, 1.0, 1.0, 0.0],
                s_blend: [1.0, 0.0, 0.0, 0.0],
            },
            season_blend: crate::tree::season::SeasonBlend::off(),
            look: crate::tree::look::Look::default(),
            wind_time: Cell::new(0.0),
            camera_bind_group,
            shadow_bind_group,
            material_layout,
            sampler,
            bark,
            leaves,
            cards,
            wire,
            prop_rocks,
            prop_grass,
            bark_mesh: None,
            root_mesh: None,
            leaf_mesh: None,
            card_mesh: None,
            prop_rock_mesh: None,
            prop_grass_mesh: None,
            forest_groups: Vec::new(),
            single_group: None,
            single_fade_group: None,
            material_pipeline_layout,
            draw_calls: Cell::new(0),
            grid,
            grid_lines: grid_data,
            terrain,
            terrain_lines: Vec::new(),
        }
    }

    /// Replace the GPU buffers for a new tree.
    pub fn upload_tree(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, tree: &TreeMesh) {
        self.bark_mesh = GpuMesh::new(device, queue, "bark", &tree.bark, false);
        self.root_mesh = GpuMesh::new(device, queue, "roots", &tree.roots, false);
        self.leaf_mesh = GpuMesh::new(device, queue, "leaves", &tree.leaves, true);
    }

    /// Replace the GPU buffers for the ground props of the single-tree scene.
    /// The prop colours are sRGB vertex colours, so they are converted to
    /// linear light on the way to the GPU. An empty mesh clears the props.
    pub fn upload_props(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        props: &crate::tree::props::GroundPropsMesh,
    ) {
        let linear = |mesh: &MeshData| -> MeshData {
            let mut out = mesh.clone();
            for colour in &mut out.colors {
                *colour = colour.map(crate::model::srgb_to_linear);
            }
            out
        };
        let rocks = linear(&props.rocks);
        let grass = linear(&props.grass);
        self.prop_rock_mesh = GpuMesh::new(device, queue, "ground rocks", &rocks, false);
        self.prop_grass_mesh = GpuMesh::new(device, queue, "ground grass", &grass, true);
    }

    /// Upload the single tree for the instanced GPU wind path: identity
    /// transform, neutral shape, roots merged into the bark and the cards as
    /// they are. A frame then bends it on the GPU without a CPU pose or a
    /// vertex re-upload.
    pub fn upload_single_tree(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        tree: &TreeMesh,
        cards: &TreeMesh,
        materials: &Materials,
        seed: u64,
    ) {
        self.upload_single_tree_lods(device, queue, &[(tree, 1.0)], cards, materials, seed);
    }

    /// Upload one or two LOD meshes of the single tree for the instanced GPU
    /// wind path, each with its signed crossfade weight: the tree's current
    /// level, and inside a fade band the neighbouring level next to it. Both
    /// draw through the same instanced pipeline as the forest, one draw call
    /// per material part each, and share the cards of the first.
    pub fn upload_single_tree_lods(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        lods: &[(&TreeMesh, f32)],
        cards: &TreeMesh,
        materials: &Materials,
        seed: u64,
    ) {
        let Some((tree, _)) = lods.first() else {
            return;
        };
        self.upload_tree(device, queue, tree);
        self.card_mesh = GpuMesh::new(device, queue, "cards", &cards.leaves, true);
        let mut built = Vec::with_capacity(2);
        for (index, (mesh, fade)) in lods.iter().take(2).enumerate() {
            let group = ForestGroup {
                name: if index == 0 {
                    "single tree".to_owned()
                } else {
                    "single tree fade".to_owned()
                },
                bark: crate::tree::forest::merge_meshes(&mesh.bark, &mesh.roots),
                leaves: mesh.leaves.clone(),
                cards: if index == 0 {
                    cards.leaves.clone()
                } else {
                    MeshData::default()
                },
                materials: materials.clone(),
                card_texture: None,
                instances: vec![single_instance(seed)],
                fades: vec![*fade],
            };
            built.push(GpuForestGroup::new(
                device,
                queue,
                &self.material_layout,
                &self.sampler,
                &group,
                true,
            ));
        }
        let mut built = built.into_iter();
        self.single_group = built.next();
        self.single_fade_group = built.next();
    }

    /// Rewrite the LOD crossfade weights of the single tree's groups in place,
    /// without re-uploading any mesh. `primary` belongs to the group of the
    /// current level and `partner` to the neighbouring level, present exactly
    /// while the tree is inside a fade band. Returns false when the loaded
    /// groups do not match the request, so the caller uploads the LODs again.
    pub fn set_single_fade(
        &mut self,
        queue: &wgpu::Queue,
        primary: f32,
        partner: Option<f32>,
    ) -> bool {
        let Some(group) = self.single_group.as_mut() else {
            return false;
        };
        if partner.is_some() != self.single_fade_group.is_some() {
            return false;
        }
        let clean = |fade: f32| {
            if fade.is_finite() {
                fade.clamp(-1.0, 1.0)
            } else {
                1.0
            }
        };
        let primary = clean(primary);
        let data = [GpuInstance::single(group.seed, group.height).with_fade(primary)];
        queue.write_buffer(&group.instance_buffer, 0, bytemuck::cast_slice(&data));
        group.fades = vec![primary];
        if let (Some(partner), Some(partner_group)) = (partner, self.single_fade_group.as_mut()) {
            let partner = clean(partner);
            let data = [
                GpuInstance::single(partner_group.seed, partner_group.height).with_fade(partner),
            ];
            queue.write_buffer(
                &partner_group.instance_buffer,
                0,
                bytemuck::cast_slice(&data),
            );
            partner_group.fades = vec![partner];
        }
        true
    }

    /// Replace the cards of the single-tree instanced group. An empty mesh
    /// clears them.
    pub fn update_single_cards(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        cards: &TreeMesh,
    ) {
        if let Some(group) = &mut self.single_group {
            group.card_mesh = GpuMesh::new(device, queue, "single cards", &cards.leaves, true);
        }
    }

    /// Replace the vertices of the current mesh, keeping its buffers and
    /// indices. Used for wind poses, which move points but do not change the
    /// topology. Falls back to a full upload when the counts differ.
    pub fn update_vertices(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, tree: &TreeMesh) {
        let bark_ok = reuse_mesh(&self.bark_mesh, queue, &tree.bark, false);
        let root_ok = reuse_mesh(&self.root_mesh, queue, &tree.roots, false);
        let leaf_ok = reuse_mesh(&self.leaf_mesh, queue, &tree.leaves, true);
        if !bark_ok || !root_ok || !leaf_ok {
            self.upload_tree(device, queue, tree);
        }
    }

    /// Replace the GPU buffers for the billboard cards of a forest. An empty
    /// mesh clears them, so the single tree shows no card.
    pub fn upload_cards(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, cards: &TreeMesh) {
        self.card_mesh = GpuMesh::new(device, queue, "cards", &cards.leaves, true);
        self.update_single_cards(device, queue, cards);
    }

    /// Read back the world position the instanced shader gives every vertex
    /// of the current instanced groups for one instance, one list per mesh in
    /// draw order (bark, leaves, cards). The GPU wind tests use this to hold
    /// the instanced shader to the CPU reference pose and to compare the shape
    /// variation of two trees. Needs a device that can render to Rgba32Float.
    pub fn debug_world_positions(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        instance: usize,
    ) -> Result<Vec<Vec<[f32; 3]>>, String> {
        const WIDTH: u32 = 4096;
        const HEIGHT: u32 = 256;
        let groups: Vec<&GpuForestGroup> = if !self.forest_groups.is_empty() {
            self.forest_groups.iter().collect()
        } else {
            self.single_group
                .iter()
                .chain(self.single_fade_group.iter())
                .collect()
        };
        let mut out = Vec::new();
        if groups.is_empty() {
            return Ok(out);
        }
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("grove debug world shader"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let vertex_layout = wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<GpuVertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &[
                wgpu::VertexAttribute {
                    format: wgpu::VertexFormat::Float32x3,
                    offset: 0,
                    shader_location: 0,
                },
                wgpu::VertexAttribute {
                    format: wgpu::VertexFormat::Float32x3,
                    offset: 12,
                    shader_location: 1,
                },
                wgpu::VertexAttribute {
                    format: wgpu::VertexFormat::Float32x2,
                    offset: 24,
                    shader_location: 2,
                },
                wgpu::VertexAttribute {
                    format: wgpu::VertexFormat::Float32x3,
                    offset: 32,
                    shader_location: 3,
                },
                wgpu::VertexAttribute {
                    format: wgpu::VertexFormat::Float32x4,
                    offset: 44,
                    shader_location: 4,
                },
                wgpu::VertexAttribute {
                    format: wgpu::VertexFormat::Float32x4,
                    offset: 60,
                    shader_location: 5,
                },
                wgpu::VertexAttribute {
                    format: wgpu::VertexFormat::Float32,
                    offset: 76,
                    shader_location: 6,
                },
                wgpu::VertexAttribute {
                    format: wgpu::VertexFormat::Float32,
                    offset: 80,
                    shader_location: 14,
                },
            ],
        };
        let instance_layout = wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<GpuInstance>() as u64,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &[
                wgpu::VertexAttribute {
                    format: wgpu::VertexFormat::Float32x4,
                    offset: 0,
                    shader_location: 7,
                },
                wgpu::VertexAttribute {
                    format: wgpu::VertexFormat::Float32x4,
                    offset: 16,
                    shader_location: 8,
                },
                wgpu::VertexAttribute {
                    format: wgpu::VertexFormat::Float32x4,
                    offset: 32,
                    shader_location: 9,
                },
                wgpu::VertexAttribute {
                    format: wgpu::VertexFormat::Float32x4,
                    offset: 48,
                    shader_location: 10,
                },
                wgpu::VertexAttribute {
                    format: wgpu::VertexFormat::Float32x4,
                    offset: 64,
                    shader_location: 11,
                },
                wgpu::VertexAttribute {
                    format: wgpu::VertexFormat::Float32x4,
                    offset: 80,
                    shader_location: 12,
                },
                wgpu::VertexAttribute {
                    format: wgpu::VertexFormat::Float32x4,
                    offset: 96,
                    shader_location: 13,
                },
            ],
        };
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("debug world positions pipeline"),
            layout: Some(&self.material_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("mesh_instanced_debug_vs"),
                compilation_options: Default::default(),
                buffers: &[Some(vertex_layout), Some(instance_layout)],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("mesh_world_fs"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: wgpu::TextureFormat::Rgba32Float,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::PointList,
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("debug world positions"),
            size: wgpu::Extent3d {
                width: WIDTH,
                height: HEIGHT,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba32Float,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let bytes_per_row = WIDTH * 16;
        for group in groups {
            for (mesh, bind_group) in [
                (&group.bark_mesh, &group.bark.bind_group),
                (&group.leaf_mesh, &group.leaves.bind_group),
                (&group.card_mesh, &group.cards.bind_group),
            ] {
                let Some(mesh) = mesh else {
                    continue;
                };
                if mesh.vertex_count == 0 {
                    out.push(Vec::new());
                    continue;
                }
                if mesh.vertex_count > WIDTH * 64 {
                    return Err("mesh too large for the debug world readback".to_owned());
                }
                let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
                    label: Some("debug world positions"),
                });
                {
                    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                        label: Some("debug world positions pass"),
                        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                            view: &view,
                            depth_slice: None,
                            resolve_target: None,
                            ops: wgpu::Operations {
                                load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                                store: wgpu::StoreOp::Store,
                            },
                        })],
                        depth_stencil_attachment: None,
                        timestamp_writes: None,
                        occlusion_query_set: None,
                        multiview_mask: None,
                    });
                    pass.set_pipeline(&pipeline);
                    pass.set_bind_group(0, &self.camera_bind_group, &[]);
                    pass.set_bind_group(1, bind_group, &[]);
                    pass.set_vertex_buffer(0, mesh.vertices.slice(..));
                    pass.set_vertex_buffer(1, group.instance_buffer.slice(..));
                    let first = instance as u32;
                    pass.draw(0..mesh.vertex_count, first..first + 1);
                }
                let readback = device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("debug world readback"),
                    size: u64::from(bytes_per_row) * u64::from(HEIGHT),
                    usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                    mapped_at_creation: false,
                });
                encoder.copy_texture_to_buffer(
                    wgpu::TexelCopyTextureInfo {
                        texture: &texture,
                        mip_level: 0,
                        origin: wgpu::Origin3d::ZERO,
                        aspect: wgpu::TextureAspect::All,
                    },
                    wgpu::TexelCopyBufferInfo {
                        buffer: &readback,
                        layout: wgpu::TexelCopyBufferLayout {
                            offset: 0,
                            bytes_per_row: Some(bytes_per_row),
                            rows_per_image: Some(HEIGHT),
                        },
                    },
                    wgpu::Extent3d {
                        width: WIDTH,
                        height: HEIGHT,
                        depth_or_array_layers: 1,
                    },
                );
                queue.submit(Some(encoder.finish()));
                let slice = readback.slice(..);
                let (sender, receiver) = std::sync::mpsc::channel();
                slice.map_async(wgpu::MapMode::Read, move |result| {
                    let _ = sender.send(result);
                });
                device
                    .poll(wgpu::PollType::wait_indefinitely())
                    .map_err(|error| format!("The GPU did not finish the readback: {error}"))?;
                match receiver.recv() {
                    Ok(Ok(())) => {}
                    Ok(Err(error)) => return Err(format!("The readback failed: {error}")),
                    Err(_) => return Err("The readback channel closed.".to_owned()),
                }
                let data = slice
                    .get_mapped_range()
                    .map_err(|error| format!("The readback map failed: {error}"))?;
                let mut positions = Vec::with_capacity(mesh.vertex_count as usize);
                for index in 0..mesh.vertex_count {
                    let offset = ((index / WIDTH) * bytes_per_row + (index % WIDTH) * 16) as usize;
                    let x = f32::from_le_bytes(data[offset..offset + 4].try_into().unwrap());
                    let y = f32::from_le_bytes(data[offset + 4..offset + 8].try_into().unwrap());
                    let z = f32::from_le_bytes(data[offset + 8..offset + 12].try_into().unwrap());
                    positions.push([x, y, z]);
                }
                drop(data);
                readback.unmap();
                out.push(positions);
            }
        }
        Ok(out)
    }

    /// Move the cards to their new wind pose, keeping their buffers.
    pub fn update_cards(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, cards: &TreeMesh) {
        if !reuse_mesh(&self.card_mesh, queue, &cards.leaves, true) {
            self.upload_cards(device, queue, cards);
        }
    }

    /// Replace every instanced draw group of the current forest: one group per
    /// species and LOD, each with its own instance buffer. An empty slice
    /// returns to the single-tree draw path.
    pub fn upload_forest(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        groups: &[ForestGroup],
    ) {
        self.forest_groups = groups
            .iter()
            .filter(|group| !group.instances.is_empty())
            .map(|group| {
                GpuForestGroup::new(
                    device,
                    queue,
                    &self.material_layout,
                    &self.sampler,
                    group,
                    false,
                )
            })
            .collect();
    }

    /// Refresh the instance buffers of the current forest groups from a new
    /// group plan for a moved camera: same groups, same meshes, only the
    /// crossfade weights and, at a level flip, the membership of each group
    /// change. Returns false when the plan does not name exactly the loaded
    /// groups, so the caller uploads the whole forest again.
    pub fn update_forest_fades(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        plan: &[crate::tree::forest::GroupPlan],
    ) -> bool {
        if self.forest_groups.is_empty() || plan.len() != self.forest_groups.len() {
            return false;
        }
        let mut order = Vec::with_capacity(plan.len());
        for planned in plan {
            let Some(index) = self
                .forest_groups
                .iter()
                .position(|group| group.name == planned.name)
            else {
                return false;
            };
            if order.contains(&index) {
                return false;
            }
            order.push(index);
        }
        for (planned, &index) in plan.iter().zip(&order) {
            let group = &mut self.forest_groups[index];
            if group.single {
                continue;
            }
            let fades: Vec<f32> = (0..planned.instances.len())
                .map(|index| planned.fades.get(index).copied().unwrap_or(1.0))
                .collect();
            if group.instances == planned.instances && group.fades == fades {
                continue;
            }
            let data: Vec<GpuInstance> = planned
                .instances
                .iter()
                .enumerate()
                .map(|(index, instance)| {
                    GpuInstance::from_tree(instance, group.height).with_fade(fades[index])
                })
                .collect();
            if data.len() == group.instance_count as usize {
                queue.write_buffer(&group.instance_buffer, 0, bytemuck::cast_slice(&data));
            } else {
                group.instance_buffer = create_buffer(
                    device,
                    queue,
                    &format!("{} instances", group.name),
                    bytemuck::cast_slice(&data),
                    wgpu::BufferUsages::VERTEX,
                );
                group.instance_count = data.len() as u32;
            }
            group.instances = planned.instances.clone();
            group.fades = fades;
        }
        true
    }

    /// Drop the forest groups, so the next frame draws the single tree again.
    pub fn clear_forest(&mut self) {
        self.forest_groups.clear();
    }

    /// Set the wind the instanced forest vertex shader uses. The forest wind
    /// is a pure function of the settings and the clock, so one uniform per
    /// frame replaces posing and re-uploading every tree.
    pub fn set_forest_wind(&mut self, queue: &wgpu::Queue, wind: &Wind, time: f32) {
        let mut wind = wind.clamped();
        if !time.is_finite() || !wind.is_moving() {
            wind.strength = 0.0;
        }
        let time = if time.is_finite() { time.max(0.0) } else { 0.0 };
        let direction = wind.direction();
        self.wind_uniform.a = [
            direction.x,
            direction.z,
            wind.strength,
            wind.trunk.clamp(0.0, 2.0),
        ];
        self.wind_uniform.b = [
            wind.gust_amount,
            wind.flutter.clamp(0.0, 2.0),
            wind.gust_strength,
            wind.gust_length,
        ];
        self.wind_uniform.c = [wind.gust_speed, time, wind.speed, wind.gust_scale];
        queue.write_buffer(&self.forest_wind, 0, bytemuck::bytes_of(&self.wind_uniform));
        self.wind_time.set(time);
    }

    /// Write the GPU season blend into the same uniform the wind uses. The
    /// shader tints leaves and bark, drops leaves and mixes snow per frame
    /// from these values, so a season change never rebuilds a mesh. A blend
    /// with amount 1 turns the override off and leaves the material uniforms
    /// in charge.
    pub fn set_season_blend(
        &mut self,
        queue: &wgpu::Queue,
        blend: &crate::tree::season::SeasonBlend,
    ) {
        let clean3 = |colour: [f32; 3]| -> [f32; 4] {
            [
                if colour[0].is_finite() {
                    colour[0].clamp(0.0, 1.0)
                } else {
                    0.0
                },
                if colour[1].is_finite() {
                    colour[1].clamp(0.0, 1.0)
                } else {
                    0.0
                },
                if colour[2].is_finite() {
                    colour[2].clamp(0.0, 1.0)
                } else {
                    0.0
                },
                0.0,
            ]
        };
        let unit = |value: f32| -> f32 {
            if value.is_finite() {
                value.clamp(0.0, 1.0)
            } else {
                0.0
            }
        };
        let mut leaf_from = clean3(blend.leaf_from);
        leaf_from[3] = unit(blend.density_from);
        let mut leaf_to = clean3(blend.leaf_to);
        leaf_to[3] = unit(blend.density_to);
        let mut bark_from = clean3(blend.bark_from);
        bark_from[3] = unit(blend.snow_from);
        let mut bark_to = clean3(blend.bark_to);
        bark_to[3] = unit(blend.snow_to);
        self.wind_uniform.s_leaf_from = leaf_from;
        self.wind_uniform.s_leaf_to = leaf_to;
        self.wind_uniform.s_bark_from = bark_from;
        self.wind_uniform.s_bark_to = bark_to;
        self.wind_uniform.s_blend = [
            blend.t(),
            if blend.is_active() { 1.0 } else { 0.0 },
            0.0,
            0.0,
        ];
        self.season_blend = *blend;
        queue.write_buffer(&self.forest_wind, 0, bytemuck::bytes_of(&self.wind_uniform));
    }

    /// The season blend last written into the wind uniform.
    pub fn season_blend(&self) -> &crate::tree::season::SeasonBlend {
        &self.season_blend
    }

    /// Set the lighting and look the next frames draw with: sun, sky, ambient
    /// fill, image grade, shadow and fog. Clamped, so a bad value never
    /// reaches the shader as NaN.
    pub fn set_look(&mut self, look: &crate::tree::look::Look) {
        self.look = look.clamped();
    }

    /// The lighting and look last set.
    pub fn look(&self) -> &crate::tree::look::Look {
        &self.look
    }

    /// The wind clock last written to the instanced shader, in seconds.
    pub fn wind_time(&self) -> f32 {
        self.wind_time.get()
    }

    /// Draw calls issued by the last draw.
    pub fn draw_calls(&self) -> u32 {
        self.draw_calls.get()
    }

    /// Replace the heightfield wire grid the forest stands on. An empty slice
    /// brings the ordinary flat grid back.
    pub fn upload_terrain(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        lines: &[[f32; 3]],
    ) {
        self.terrain_lines = lines
            .iter()
            .map(|position| GridVertex {
                position: *position,
                color: [0.34, 0.50, 0.28, 0.85],
            })
            .collect();
        self.terrain = create_buffer(
            device,
            queue,
            "terrain grid",
            bytemuck::cast_slice(&self.terrain_lines),
            wgpu::BufferUsages::VERTEX,
        );
    }

    /// Load the baked billboard image into the card material. The image holds
    /// its own light, so the shader draws it as it was baked.
    pub fn load_card_texture(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        image: &image::RgbaImage,
    ) {
        upload_card_into(
            device,
            queue,
            &self.material_layout,
            &self.sampler,
            &mut self.cards,
            image,
        );
        for group in [self.single_group.as_mut(), self.single_fade_group.as_mut()]
            .into_iter()
            .flatten()
        {
            upload_card_into(
                device,
                queue,
                &self.material_layout,
                &self.sampler,
                &mut group.cards,
                image,
            );
        }
    }

    /// Load a leaf or bark texture from disk. An empty path clears the slot.
    /// A leaf path loads the 2x2 leaf atlas with its normal and roughness maps.
    pub fn load_texture(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        slot: MaterialSlot,
        path: &str,
    ) -> Result<(), String> {
        let material = match slot {
            MaterialSlot::Bark => &mut self.bark,
            MaterialSlot::Leaves => &mut self.leaves,
        };
        load_material_texture(
            device,
            queue,
            &self.material_layout,
            &self.sampler,
            material,
            slot,
            path,
        )?;
        for group in [self.single_group.as_mut(), self.single_fade_group.as_mut()]
            .into_iter()
            .flatten()
        {
            let material = match slot {
                MaterialSlot::Bark => &mut group.bark,
                MaterialSlot::Leaves => &mut group.leaves,
            };
            load_material_texture(
                device,
                queue,
                &self.material_layout,
                &self.sampler,
                material,
                slot,
                path,
            )?;
        }
        Ok(())
    }

    /// Draw one frame into `color_view`. The caller owns the target, so this
    /// works for the egui viewport and for an offscreen headless texture.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        view_proj: Mat4,
        materials: &Materials,
        mode: DisplayMode,
        light_on: bool,
        color_view: &wgpu::TextureView,
        depth_view: &wgpu::TextureView,
        backdrop: Backdrop,
        shadow: Option<[f32; 3]>,
        tree_visible: bool,
        grid_on: bool,
        // The texture size, when the ambient occlusion pass should run.
        ao: Option<[u32; 2]>,
    ) {
        let look = self.look.gpu();
        // The eye sits at the translation of the inverse view-projection; the
        // projection may carry a scale, so divide by the homogeneous w.
        let raw_eye = view_proj.inverse().w_axis;
        let eye = if raw_eye.w.abs() > 1e-6 {
            raw_eye / raw_eye.w
        } else {
            raw_eye
        };
        // The ray of the screen centre and the ray steps along ndc x and y,
        // from the inverse projection. The sky uses them to find the true
        // horizon above the ground line.
        let inverse = view_proj.inverse();
        let far = |x: f32, y: f32| -> glam::Vec3 {
            let p = inverse * glam::Vec4::new(x, y, 1.0, 1.0);
            if p.w.abs() < 1e-9 {
                glam::Vec3::ZERO
            } else {
                glam::Vec3::new(p.x / p.w, p.y / p.w, p.z / p.w) - eye.truncate()
            }
        };
        let centre = far(0.0, 0.0);
        let step_x = (far(1.0, 0.0) - far(-1.0, 0.0)) * 0.5;
        let step_y = (far(0.0, 1.0) - far(0.0, -1.0)) * 0.5;
        let ray = |v: glam::Vec3| [v.x, v.y, v.z, 0.0];
        // The sun's shadow box, fitted around the part of the scene the camera
        // can see. Casters between the sun and that box are included too.
        let sun = glam::Vec3::from_array(self.look.sun_dir());
        let cast_shadow = light_on
            && !matches!(mode, DisplayMode::Wireframe)
            && backdrop != Backdrop::Transparent
            && self.look.backdrop != crate::tree::look::LookBackdrop::StudioNeutral
            && self.look.shadow_strength > 0.001;
        let light_matrix = sun_shadow_matrix(view_proj, sun);
        let uniform = CameraUniform {
            view_proj: view_proj.to_cols_array_2d(),
            // w is the light switch: 1 is lit, 0 is ambient only.
            light_dir: [
                look.light_dir[0],
                look.light_dir[1],
                look.light_dir[2],
                if light_on { 1.0 } else { 0.0 },
            ],
            sun: look.sun,
            ambient: look.ambient,
            bounce: look.bounce,
            fog: look.fog,
            tone: look.tone,
            sky_top: look.sky_top,
            sky_horizon: look.sky_horizon,
            camera_pos: [eye.x, eye.y, eye.z, self.look.light_shafts.clamp(0.0, 1.0)],
            sky_ray: [
                ray(step_x),
                ray(step_y),
                if centre.is_finite() && centre.length_squared() > 1e-12 {
                    ray(centre)
                } else {
                    [0.0, 0.0, -1.0, 0.0]
                },
            ],
            shaft: look.shaft,
            shaft_colour: look.shaft_colour,
            light_view_proj: light_matrix.to_cols_array_2d(),
            shadow: [
                self.look.shadow_strength.clamp(0.0, 1.0),
                self.look.shadow_softness.clamp(0.0, 1.0),
                1.0 / SHADOW_SIZE as f32,
                if cast_shadow { 1.0 } else { 0.0 },
            ],
            fog_shape: look.fog_shape,
        };
        queue.write_buffer(&self.camera_buffer, 0, bytemuck::bytes_of(&uniform));

        queue.write_buffer(
            &self.bark.uniform,
            0,
            bytemuck::bytes_of(&bark_uniform(materials, mode)),
        );
        queue.write_buffer(
            &self.leaves.uniform,
            0,
            bytemuck::bytes_of(&leaf_uniform(materials, mode)),
        );
        // A card draws the baked image as it is: white colour, no atlas cell,
        // no tiling and a cutout at half alpha, so the leaf edge stays clean.
        queue.write_buffer(
            &self.cards.uniform,
            0,
            bytemuck::bytes_of(&cards_uniform(mode)),
        );
        queue.write_buffer(
            &self.prop_rocks.uniform,
            0,
            bytemuck::bytes_of(&prop_rock_uniform(mode)),
        );
        queue.write_buffer(
            &self.prop_grass.uniform,
            0,
            bytemuck::bytes_of(&prop_grass_uniform(mode)),
        );

        for group in &self.forest_groups {
            queue.write_buffer(
                &group.bark.uniform,
                0,
                bytemuck::bytes_of(&bark_uniform(&group.materials, mode)),
            );
            queue.write_buffer(
                &group.leaves.uniform,
                0,
                bytemuck::bytes_of(&leaf_uniform(&group.materials, mode)),
            );
            queue.write_buffer(
                &group.cards.uniform,
                0,
                bytemuck::bytes_of(&cards_uniform(mode)),
            );
        }
        // The single tree follows the live material settings, exactly like
        // the non-instanced material uniforms above.
        for group in self
            .single_group
            .iter()
            .chain(self.single_fade_group.iter())
        {
            queue.write_buffer(
                &group.bark.uniform,
                0,
                bytemuck::bytes_of(&bark_uniform(materials, mode)),
            );
            queue.write_buffer(
                &group.leaves.uniform,
                0,
                bytemuck::bytes_of(&leaf_uniform(materials, mode)),
            );
            queue.write_buffer(
                &group.cards.uniform,
                0,
                bytemuck::bytes_of(&cards_uniform(mode)),
            );
        }

        let clear = match backdrop {
            Backdrop::Transparent => wgpu::Color {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 0.0,
            },
            _ => wgpu::Color {
                r: 0.07,
                g: 0.08,
                b: 0.10,
                a: 1.0,
            },
        };

        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("grove scene"),
        });
        // The sun shadow pass: the casters from the light's point of view, in
        // the same instanced or single-tree order as the scene pass below.
        if cast_shadow && tree_visible {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("grove sun shadow pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.shadow_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        // Packed depth 1.0: nothing between this texel and the sun.
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: 1.0,
                            g: 1.0,
                            b: 0.0,
                            a: 1.0,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.shadow_depth_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_bind_group(0, &self.shadow_bind_group, &[]);
            let single = self.forest_groups.is_empty() && self.single_group.is_some();
            if !self.forest_groups.is_empty() || single {
                let groups: Vec<&GpuForestGroup> = if single {
                    self.single_group
                        .iter()
                        .chain(self.single_fade_group.iter())
                        .collect()
                } else {
                    self.forest_groups.iter().collect()
                };
                for group in &groups {
                    if let Some(mesh) = &group.bark_mesh {
                        pass.set_pipeline(&self.shadow_bark_instanced_pipeline);
                        mesh.draw_instanced(
                            &mut pass,
                            &group.instance_buffer,
                            group.instance_count,
                        );
                    }
                    if let Some(mesh) = &group.leaf_mesh {
                        pass.set_pipeline(&self.shadow_leaf_instanced_pipeline);
                        mesh.draw_instanced(
                            &mut pass,
                            &group.instance_buffer,
                            group.instance_count,
                        );
                    }
                }
            } else {
                for mesh in [&self.bark_mesh, &self.root_mesh].into_iter().flatten() {
                    pass.set_pipeline(&self.shadow_bark_pipeline);
                    mesh.draw(&mut pass);
                }
                for mesh in [&self.leaf_mesh, &self.card_mesh].into_iter().flatten() {
                    pass.set_pipeline(&self.shadow_leaf_pipeline);
                    mesh.draw(&mut pass);
                }
                for mesh in [&self.prop_rock_mesh, &self.prop_grass_mesh]
                    .into_iter()
                    .flatten()
                {
                    pass.set_pipeline(&self.shadow_bark_pipeline);
                    mesh.draw(&mut pass);
                }
            }
        }
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("grove scene pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: color_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(clear),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: depth_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });

            if backdrop != Backdrop::Transparent {
                pass.set_pipeline(&self.sky_pipeline);
                pass.set_bind_group(0, &self.camera_bind_group, &[]);
                pass.draw(0..3, 0..1);
            }

            // The soil floor sits under flat ground: it gives the trees and
            // props something to stand on instead of a bare sky gradient. A
            // hill heightfield keeps its wire terrain instead.
            let flat_ground = self.terrain_lines.is_empty()
                || self
                    .terrain_lines
                    .iter()
                    .all(|line| line.position[1].abs() < 0.02);
            if backdrop == Backdrop::Viewport
                && flat_ground
                && self.look.backdrop != crate::tree::look::LookBackdrop::StudioNeutral
            {
                pass.set_pipeline(&self.ground_pipeline);
                pass.set_bind_group(0, &self.camera_bind_group, &[]);
                pass.set_vertex_buffer(0, self.ground.slice(..));
                pass.draw(0..6, 0..1);
            }

            if backdrop == Backdrop::Viewport && grid_on {
                pass.set_pipeline(&self.grid_pipeline);
                pass.set_bind_group(0, &self.camera_bind_group, &[]);
                // Clip the grid to the view frustum before drawing. See
                // `clip_segment` for why the rasterizer needs this. A
                // heightfield terrain replaces the flat grid when it is set.
                let (lines, buffer) = if self.terrain_lines.is_empty() {
                    (&self.grid_lines, &self.grid)
                } else {
                    (&self.terrain_lines, &self.terrain)
                };
                let clipped = clip_grid(lines, view_proj);
                queue.write_buffer(buffer, 0, bytemuck::cast_slice(&clipped));
                pass.set_vertex_buffer(0, buffer.slice(..));
                pass.draw(0..clipped.len() as u32, 0..1);
            }

            // A soft ground shadow under the crown: a triangle fan with an
            // alpha falloff to zero at the rim, shifted a little away from the
            // light. It is not a shadow map, but it reads as dappled shade.
            let shadow_alpha = self.look.shadow_alpha();
            if let Some([x, z, radius]) = shadow
                && shadow_alpha > 0.001
            {
                let radius = radius.max(0.05);
                // The shadow falls away from the sun, so turning the sun
                // moves the ground shadow with it.
                let sun = self.look.sun_dir();
                let cx = x - radius * 0.30 * sun[0];
                let cz = z - radius * 0.30 * sun[2];
                // Softer shadows fade out earlier and reach a little less.
                let soft = self.look.shadow_softness.clamp(0.0, 1.0);
                let reach = 0.80 + 0.30 * soft;
                let ga = |base: f32| base * shadow_alpha;
                // Ring radius as a fraction of the shadow reach and its alpha.
                let rings: [(f32, f32); 6] = [
                    (0.0, ga(0.56)),
                    (0.24 * reach, ga(0.52)),
                    (0.48 * reach, ga(0.44)),
                    (0.70 * reach, ga(0.30)),
                    (0.88 * reach, ga(0.15)),
                    (1.06 * reach, 0.0),
                ];
                // An ellipse a little wider across than along the light.
                let squash = 0.88;
                let segments = 44usize;
                let mut vertices = Vec::with_capacity((rings.len() - 1) * segments * 6);
                let point = |ring: usize, index: usize| -> GridVertex {
                    let (reach, alpha) = rings[ring];
                    let angle = index as f32 / segments as f32 * std::f32::consts::TAU;
                    let px = cx + angle.cos() * radius * reach;
                    let pz = cz + angle.sin() * radius * reach * squash;
                    GridVertex {
                        position: [px, 0.014, pz],
                        color: [0.0, 0.0, 0.0, alpha],
                    }
                };
                for ring in 0..rings.len() - 1 {
                    for index in 0..segments {
                        let next = (index + 1) % segments;
                        let inner0 = point(ring, index);
                        let inner1 = point(ring, next);
                        let outer0 = point(ring + 1, index);
                        let outer1 = point(ring + 1, next);
                        vertices
                            .extend_from_slice(&[inner0, inner1, outer0, inner1, outer1, outer0]);
                    }
                }
                let count = vertices.len() as u32;
                queue.write_buffer(&self.shadow, 0, bytemuck::cast_slice(&vertices));
                pass.set_pipeline(&self.shadow_pipeline);
                pass.set_bind_group(0, &self.camera_bind_group, &[]);
                pass.set_vertex_buffer(0, self.shadow.slice(..));
                pass.draw(0..count, 0..1);
            }

            let single_draw = self.forest_groups.is_empty() && self.single_group.is_some();
            if tree_visible && (!self.forest_groups.is_empty() || single_draw) {
                let groups: Vec<&GpuForestGroup> = if single_draw {
                    self.single_group
                        .iter()
                        .chain(self.single_fade_group.iter())
                        .collect()
                } else {
                    self.forest_groups.iter().collect()
                };
                let mut calls = 0u32;
                match mode {
                    DisplayMode::Wireframe => {
                        pass.set_pipeline(&self.line_instanced_pipeline);
                        pass.set_bind_group(0, &self.camera_bind_group, &[]);
                        pass.set_bind_group(1, &self.wire.bind_group, &[]);
                        for group in &groups {
                            for mesh in [&group.bark_mesh, &group.leaf_mesh, &group.card_mesh]
                                .into_iter()
                                .flatten()
                            {
                                mesh.draw_lines_instanced(
                                    &mut pass,
                                    &group.instance_buffer,
                                    group.instance_count,
                                );
                                calls += 1;
                            }
                        }
                    }
                    _ => {
                        // One instanced draw per species, LOD and material part.
                        for group in &groups {
                            if let Some(mesh) = &group.bark_mesh {
                                pass.set_pipeline(&self.bark_instanced_pipeline);
                                pass.set_bind_group(0, &self.camera_bind_group, &[]);
                                pass.set_bind_group(1, &group.bark.bind_group, &[]);
                                mesh.draw_instanced(
                                    &mut pass,
                                    &group.instance_buffer,
                                    group.instance_count,
                                );
                                calls += 1;
                            }
                            if let Some(mesh) = &group.leaf_mesh {
                                pass.set_pipeline(&self.leaf_instanced_pipeline);
                                pass.set_bind_group(0, &self.camera_bind_group, &[]);
                                pass.set_bind_group(1, &group.leaves.bind_group, &[]);
                                mesh.draw_instanced(
                                    &mut pass,
                                    &group.instance_buffer,
                                    group.instance_count,
                                );
                                calls += 1;
                            }
                            if let Some(mesh) = &group.card_mesh {
                                pass.set_pipeline(&self.leaf_instanced_pipeline);
                                pass.set_bind_group(0, &self.camera_bind_group, &[]);
                                pass.set_bind_group(1, &group.cards.bind_group, &[]);
                                mesh.draw_instanced(
                                    &mut pass,
                                    &group.instance_buffer,
                                    group.instance_count,
                                );
                                calls += 1;
                            }
                        }
                    }
                }
                self.draw_calls.set(calls);
            } else if tree_visible {
                let mut calls = 0u32;
                match mode {
                    DisplayMode::Wireframe => {
                        pass.set_pipeline(&self.line_pipeline);
                        pass.set_bind_group(0, &self.camera_bind_group, &[]);
                        pass.set_bind_group(1, &self.wire.bind_group, &[]);
                        for mesh in [
                            &self.bark_mesh,
                            &self.root_mesh,
                            &self.leaf_mesh,
                            &self.card_mesh,
                        ]
                        .into_iter()
                        .flatten()
                        {
                            mesh.draw_lines(&mut pass);
                            calls += 1;
                        }
                    }
                    _ => {
                        if let Some(bark_mesh) = &self.bark_mesh {
                            pass.set_pipeline(&self.bark_pipeline);
                            pass.set_bind_group(0, &self.camera_bind_group, &[]);
                            pass.set_bind_group(1, &self.bark.bind_group, &[]);
                            bark_mesh.draw(&mut pass);
                            calls += 1;
                        }
                        if let Some(root_mesh) = &self.root_mesh {
                            pass.set_pipeline(&self.bark_pipeline);
                            pass.set_bind_group(0, &self.camera_bind_group, &[]);
                            pass.set_bind_group(1, &self.bark.bind_group, &[]);
                            root_mesh.draw(&mut pass);
                            calls += 1;
                        }
                        if let Some(leaf_mesh) = &self.leaf_mesh {
                            pass.set_pipeline(&self.leaf_pipeline);
                            pass.set_bind_group(0, &self.camera_bind_group, &[]);
                            pass.set_bind_group(1, &self.leaves.bind_group, &[]);
                            leaf_mesh.draw(&mut pass);
                            calls += 1;
                        }
                        if let Some(card_mesh) = &self.card_mesh {
                            pass.set_pipeline(&self.leaf_pipeline);
                            pass.set_bind_group(0, &self.camera_bind_group, &[]);
                            pass.set_bind_group(1, &self.cards.bind_group, &[]);
                            card_mesh.draw(&mut pass);
                            calls += 1;
                        }
                    }
                }
                self.draw_calls.set(calls);
            } else {
                self.draw_calls.set(0);
            }
            // Ground props of the single-tree scene: grass through the leaf
            // shader, rocks through the bark shader with its stone detail.
            if tree_visible && !matches!(mode, DisplayMode::Wireframe) {
                let mut extra = 0u32;
                if let Some(mesh) = &self.prop_rock_mesh {
                    pass.set_pipeline(&self.bark_pipeline);
                    pass.set_bind_group(0, &self.camera_bind_group, &[]);
                    pass.set_bind_group(1, &self.prop_rocks.bind_group, &[]);
                    mesh.draw(&mut pass);
                    extra += 1;
                }
                if let Some(mesh) = &self.prop_grass_mesh {
                    pass.set_pipeline(&self.leaf_pipeline);
                    pass.set_bind_group(0, &self.camera_bind_group, &[]);
                    pass.set_bind_group(1, &self.prop_grass.bind_group, &[]);
                    mesh.draw(&mut pass);
                    extra += 1;
                }
                if extra > 0 {
                    self.draw_calls.set(self.draw_calls.get() + extra);
                }
            }
        }

        // Volumetric sun shafts: one additive full-screen pass that marches
        // each view ray through the air in world space, so the beams sit in
        // front of and between the plants. It reads no depth texture, so the
        // desktop viewport and the browser build draw the same beams.
        if self.look.light_shafts > 0.001
            && light_on
            && backdrop != Backdrop::Transparent
            && self.look.backdrop != crate::tree::look::LookBackdrop::StudioNeutral
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("grove shaft pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: color_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&self.shaft_pipeline);
            pass.set_bind_group(0, &self.camera_bind_group, &[]);
            pass.draw(0..3, 0..1);
        }

        // Ambient occlusion: one extra full-screen pass over the depth the
        // scene pass just wrote. It multiplies the colour by a shade factor.
        if let Some([width, height]) = ao {
            queue.write_buffer(
                &self.ao_uniform,
                0,
                bytemuck::bytes_of(&AoUniform {
                    texel: [1.0 / width.max(1) as f32, 1.0 / height.max(1) as f32],
                    // The radius is in texels and grows with the image, so the
                    // pass reads the same world distance at every window size.
                    radius: (height as f32 * 0.010).clamp(2.0, 14.0),
                    strength: 0.9,
                }),
            );
            let ao_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("ao bind group"),
                layout: &self.ao_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(depth_view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: self.ao_uniform.as_entire_binding(),
                    },
                ],
            });
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("grove ao pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: color_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&self.ao_pipeline);
            pass.set_bind_group(0, &ao_bind_group, &[]);
            pass.draw(0..3, 0..1);
        }

        queue.submit(Some(encoder.finish()));
    }
}

impl Viewport {
    pub fn new(rs: &RenderState) -> Self {
        let (color_view, depth_view) = create_targets(&rs.device, [1, 1]);
        Self {
            size: [0, 0],
            texture_id: None,
            color_view,
            depth_view,
            renderer: SceneRenderer::new(&rs.device, &rs.queue),
        }
    }

    pub fn texture_id(&self) -> Option<egui::TextureId> {
        self.texture_id
    }

    /// Replace the GPU buffers for a new tree.
    pub fn upload_tree(&mut self, rs: &RenderState, tree: &TreeMesh) {
        self.renderer.upload_tree(&rs.device, &rs.queue, tree);
    }

    /// Upload the single tree for the instanced GPU wind path.
    pub fn upload_single_tree(
        &mut self,
        rs: &RenderState,
        tree: &TreeMesh,
        cards: &TreeMesh,
        materials: &Materials,
        seed: u64,
    ) {
        self.renderer
            .upload_single_tree(&rs.device, &rs.queue, tree, cards, materials, seed);
    }

    /// Upload one or two LOD meshes of the single tree with their signed
    /// crossfade weights, through the same instanced path as the forest.
    pub fn upload_single_tree_lods(
        &mut self,
        rs: &RenderState,
        lods: &[(&TreeMesh, f32)],
        cards: &TreeMesh,
        materials: &Materials,
        seed: u64,
    ) {
        self.renderer
            .upload_single_tree_lods(&rs.device, &rs.queue, lods, cards, materials, seed);
    }

    /// Rewrite the single tree's crossfade weights in place, without
    /// re-uploading any mesh.
    pub fn set_single_fade(
        &mut self,
        rs: &RenderState,
        primary: f32,
        partner: Option<f32>,
    ) -> bool {
        self.renderer.set_single_fade(&rs.queue, primary, partner)
    }

    /// Replace the vertices of the current mesh, keeping its buffers and
    /// indices. Used for wind poses.
    pub fn update_vertices(&mut self, rs: &RenderState, tree: &TreeMesh) {
        self.renderer.update_vertices(&rs.device, &rs.queue, tree);
    }

    /// Replace the GPU buffers for the billboard cards of a forest.
    pub fn upload_cards(&mut self, rs: &RenderState, cards: &TreeMesh) {
        self.renderer.upload_cards(&rs.device, &rs.queue, cards);
    }

    /// Upload the ground props of the single-tree scene. An empty mesh clears
    /// them.
    pub fn upload_props(&mut self, rs: &RenderState, props: &crate::tree::props::GroundPropsMesh) {
        self.renderer.upload_props(&rs.device, &rs.queue, props);
    }

    /// Move the billboard cards to their new wind pose.
    pub fn update_cards(&mut self, rs: &RenderState, cards: &TreeMesh) {
        self.renderer.update_cards(&rs.device, &rs.queue, cards);
    }

    /// Show a heightfield wire grid for the forest, or the flat grid when empty.
    pub fn upload_terrain(&mut self, rs: &RenderState, lines: &[[f32; 3]]) {
        self.renderer.upload_terrain(&rs.device, &rs.queue, lines);
    }

    /// Upload one instanced draw group per species and LOD of the current
    /// forest.
    pub fn upload_forest(&mut self, rs: &RenderState, groups: &[ForestGroup]) {
        self.renderer.upload_forest(&rs.device, &rs.queue, groups);
    }

    /// Refresh the forest groups' instance buffers from a new group plan for
    /// a moved camera. Returns false when the caller should upload the groups.
    pub fn update_forest_fades(
        &mut self,
        rs: &RenderState,
        plan: &[crate::tree::forest::GroupPlan],
    ) -> bool {
        self.renderer
            .update_forest_fades(&rs.device, &rs.queue, plan)
    }

    /// Set the wind the instanced forest vertex shader uses.
    pub fn set_forest_wind(&mut self, rs: &RenderState, wind: &Wind, time: f32) {
        self.renderer.set_forest_wind(&rs.queue, wind, time);
    }

    /// Set the GPU season blend carried in the same uniform as the wind.
    pub fn set_season_blend(&mut self, rs: &RenderState, blend: &crate::tree::season::SeasonBlend) {
        self.renderer.set_season_blend(&rs.queue, blend);
    }

    /// The wind clock last given to the instanced shader, in seconds.
    pub fn wind_time(&self) -> f32 {
        self.renderer.wind_time()
    }

    /// Set the lighting and look the next viewport frames draw with.
    pub fn set_look(&mut self, look: &crate::tree::look::Look) {
        self.renderer.set_look(look);
    }

    /// The lighting and look last set on the viewport.
    pub fn look(&self) -> &crate::tree::look::Look {
        self.renderer.look()
    }

    /// The season blend last written into the wind uniform.
    pub fn season_blend(&self) -> crate::tree::season::SeasonBlend {
        *self.renderer.season_blend()
    }

    /// Draw calls issued by the last draw.
    pub fn draw_calls(&self) -> u32 {
        self.renderer.draw_calls()
    }

    /// Return to the single-tree draw path.
    pub fn clear_forest(&mut self) {
        self.renderer.clear_forest();
    }

    /// Load the baked billboard image into the card material.
    pub fn load_card_texture(&mut self, rs: &RenderState, image: &image::RgbaImage) {
        self.renderer
            .load_card_texture(&rs.device, &rs.queue, image);
    }

    /// Load a leaf or bark texture from disk. An empty path clears the slot.
    pub fn load_texture(
        &mut self,
        rs: &RenderState,
        slot: MaterialSlot,
        path: &str,
    ) -> Result<(), String> {
        self.renderer
            .load_texture(&rs.device, &rs.queue, slot, path)
    }

    /// Draw one frame into the viewport texture. Returns the egui texture to show.
    #[allow(clippy::too_many_arguments)]
    pub fn render(
        &mut self,
        rs: &RenderState,
        size_px: [u32; 2],
        camera: &OrbitCamera,
        materials: &Materials,
        mode: DisplayMode,
        light_on: bool,
        shadow: Option<[f32; 3]>,
        tree_visible: bool,
        grid_on: bool,
        ao: bool,
    ) -> Option<egui::TextureId> {
        self.ensure_target(rs, size_px);
        let aspect = self.size[0] as f32 / self.size[1].max(1) as f32;
        self.renderer.draw(
            &rs.device,
            &rs.queue,
            camera.view_projection(aspect),
            materials,
            mode,
            light_on,
            &self.color_view,
            &self.depth_view,
            Backdrop::Viewport,
            shadow,
            tree_visible,
            grid_on,
            ao.then_some(self.size),
        );
        self.texture_id
    }

    fn ensure_target(&mut self, rs: &RenderState, size: [u32; 2]) {
        // Stay inside the guaranteed wgpu texture limit.
        let size = [size[0].clamp(1, 8192), size[1].clamp(1, 8192)];
        // Supersampling: the viewport renders at twice the size and egui's
        // linear filter averages each 2x2 block of samples back down, which
        // anti-aliases leaf, needle and stem edges in the desktop and browser
        // builds alike. Large viewports keep one sample per pixel.
        let scale = if size[0] * VIEWPORT_SSAA <= 2048 && size[1] * VIEWPORT_SSAA <= 2048 {
            VIEWPORT_SSAA
        } else {
            1
        };
        let size = [size[0] * scale, size[1] * scale];
        if self.size == size && self.texture_id.is_some() {
            return;
        }

        let texture = rs.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("grove viewport color"),
            size: wgpu::Extent3d {
                width: size[0],
                height: size[1],
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: COLOR_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let color_view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let depth = rs.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("grove viewport depth"),
            size: wgpu::Extent3d {
                width: size[0],
                height: size[1],
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: DEPTH_FORMAT,
            // The AO pass samples this buffer, so it needs the extra usage.
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let depth_view = depth.create_view(&wgpu::TextureViewDescriptor::default());

        let mut renderer = rs.renderer.write();
        if let Some(old) = self.texture_id.take() {
            renderer.free_texture(&old);
        }
        let id =
            renderer.register_native_texture(&rs.device, &color_view, wgpu::FilterMode::Linear);
        drop(renderer);

        self.texture_id = Some(id);
        self.color_view = color_view;
        self.depth_view = depth_view;
        self.size = size;
    }
}

impl GpuForestGroup {
    fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        layout: &wgpu::BindGroupLayout,
        sampler: &wgpu::Sampler,
        group: &ForestGroup,
        single: bool,
    ) -> Self {
        let mut bark = MaterialGpu::new(device, queue, layout, sampler);
        let bark_path = group.materials.bark_texture.trim();
        if !bark_path.is_empty()
            && let Ok(image) = crate::assets::read_rgba(bark_path)
        {
            let (texture, _) = upload_texture(device, queue, &image);
            let (normal, _) = flat_normal_texture(device, queue);
            let (rough, _) = white_texture(device, queue);
            bark.texture = texture;
            bark.normal = normal;
            bark.rough = rough;
            bark.rebuild(device, layout, sampler);
        }
        let mut leaves = MaterialGpu::new(device, queue, layout, sampler);
        let leaf_path = group.materials.leaf_texture.trim();
        if !leaf_path.is_empty()
            && let Ok(atlas) = crate::tree::leaf_atlas::LeafAtlas::from_path(leaf_path)
        {
            let (texture, _) = upload_texture(device, queue, &atlas.image);
            let (normal, _) = upload_linear_texture(device, queue, &atlas.normal);
            let (rough, _) = upload_linear_texture(device, queue, &atlas.roughness);
            leaves.texture = texture;
            leaves.normal = normal;
            leaves.rough = rough;
            leaves.rebuild(device, layout, sampler);
        }
        let mut cards = MaterialGpu::new(device, queue, layout, sampler);
        if let Some(image) = &group.card_texture {
            let (texture, _) = upload_texture(device, queue, image);
            let (normal, _) = flat_normal_texture(device, queue);
            let (rough, _) = white_texture(device, queue);
            cards.texture = texture;
            cards.normal = normal;
            cards.rough = rough;
            cards.rebuild(device, layout, sampler);
        }
        let height = group
            .bark
            .positions
            .iter()
            .map(|p| p[1])
            .fold(0.0f32, f32::max);
        let seed = group.instances.first().map_or(0, |i| i.seed_offset);
        let fades: Vec<f32> = if single {
            vec![group.fades.first().copied().unwrap_or(1.0)]
        } else {
            (0..group.instances.len())
                .map(|index| group.fades.get(index).copied().unwrap_or(1.0))
                .collect()
        };
        let instances: Vec<GpuInstance> = if single {
            vec![GpuInstance::single(seed, height).with_fade(fades[0])]
        } else {
            group
                .instances
                .iter()
                .enumerate()
                .map(|(index, instance)| {
                    GpuInstance::from_tree(instance, height).with_fade(fades[index])
                })
                .collect()
        };
        let instance_count = instances.len() as u32;
        let instance_buffer = create_buffer(
            device,
            queue,
            &format!("{} instances", group.name),
            bytemuck::cast_slice(&instances),
            wgpu::BufferUsages::VERTEX,
        );
        let bark_mesh = GpuMesh::new(device, queue, "forest bark", &group.bark, false);
        let leaf_mesh = GpuMesh::new(device, queue, "forest leaves", &group.leaves, true);
        let card_mesh = GpuMesh::new(device, queue, "forest cards", &group.cards, true);
        Self {
            name: group.name.clone(),
            bark,
            leaves,
            cards,
            bark_mesh,
            leaf_mesh,
            card_mesh,
            instance_buffer,
            instance_count,
            materials: group.materials.clone(),
            instances: group.instances.clone(),
            fades,
            height,
            seed,
            single,
        }
    }
}

/// Upload a bark or leaf texture (or clear it for an empty path) and rebuild
/// the material bind group.
fn load_material_texture(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    layout: &wgpu::BindGroupLayout,
    sampler: &wgpu::Sampler,
    material: &mut MaterialGpu,
    slot: MaterialSlot,
    path: &str,
) -> Result<(), String> {
    if matches!(slot, MaterialSlot::Leaves) && !path.trim().is_empty() {
        let atlas = crate::tree::leaf_atlas::LeafAtlas::from_path(path)?;
        let (texture, _) = upload_texture(device, queue, &atlas.image);
        let (normal, _) = upload_linear_texture(device, queue, &atlas.normal);
        let (rough, _) = upload_linear_texture(device, queue, &atlas.roughness);
        material.texture = texture;
        material.normal = normal;
        material.rough = rough;
    } else {
        let (texture, _) = white_texture(device, queue);
        let (normal, _) = flat_normal_texture(device, queue);
        let (rough, _) = white_texture(device, queue);
        material.texture = texture;
        material.normal = normal;
        material.rough = rough;
    }
    material.rebuild(device, layout, sampler);
    Ok(())
}

/// Upload a baked billboard image into a card material and rebuild its bind
/// group.
fn upload_card_into(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    layout: &wgpu::BindGroupLayout,
    sampler: &wgpu::Sampler,
    material: &mut MaterialGpu,
    image: &image::RgbaImage,
) {
    let (texture, _) = upload_texture(device, queue, image);
    let (normal, _) = flat_normal_texture(device, queue);
    let (rough, _) = white_texture(device, queue);
    material.texture = texture;
    material.normal = normal;
    material.rough = rough;
    material.rebuild(device, layout, sampler);
}

impl MaterialGpu {
    fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        layout: &wgpu::BindGroupLayout,
        sampler: &wgpu::Sampler,
    ) -> Self {
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("material uniform"),
            size: std::mem::size_of::<MaterialUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let (texture, view) = white_texture(device, queue);
        let (normal, normal_view) = flat_normal_texture(device, queue);
        let (rough, rough_view) = white_texture(device, queue);
        let bind_group = material_bind_group(
            device,
            layout,
            sampler,
            &uniform,
            &view,
            &normal_view,
            &rough_view,
        );
        Self {
            uniform,
            bind_group,
            texture,
            normal,
            rough,
        }
    }

    /// Rebuild the bind group from the current colour, normal and roughness
    /// textures.
    fn rebuild(
        &mut self,
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        sampler: &wgpu::Sampler,
    ) {
        let view = self
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let normal_view = self
            .normal
            .create_view(&wgpu::TextureViewDescriptor::default());
        let rough_view = self
            .rough
            .create_view(&wgpu::TextureViewDescriptor::default());
        self.bind_group = material_bind_group(
            device,
            layout,
            sampler,
            &self.uniform,
            &view,
            &normal_view,
            &rough_view,
        );
    }
}

/// Pack every vertex of a mesh with its wind channels, so the instanced
/// vertex shader can bend it without a separate buffer.
fn gpu_vertices(data: &MeshData, leaf: bool) -> Vec<GpuVertex> {
    data.positions
        .iter()
        .zip(&data.normals)
        .zip(&data.uvs)
        .enumerate()
        .map(|(index, ((p, n), uv))| GpuVertex {
            position: *p,
            normal: *n,
            uv: *uv,
            color: crate::tree::bake::vertex_colour(data, index),
            wind_a: [
                data.sway.get(index).copied().unwrap_or(0.0),
                data.phase.get(index).copied().unwrap_or(0.0),
                data.sway_response.get(index).copied().unwrap_or(1.0),
                data.flutter_response.get(index).copied().unwrap_or(1.0),
            ],
            wind_b: [
                data.pivots.get(index).copied().unwrap_or(*p)[0],
                data.pivots.get(index).copied().unwrap_or(*p)[1],
                data.pivots.get(index).copied().unwrap_or(*p)[2],
                data.trunk.get(index).copied().unwrap_or(0.0),
            ],
            leaf: if leaf { 1.0 } else { 0.0 },
            shade: data.shade.get(index).copied().unwrap_or(1.0),
        })
        .collect()
}

impl GpuMesh {
    fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        label: &str,
        data: &MeshData,
        leaf: bool,
    ) -> Option<Self> {
        if data.is_empty() {
            return None;
        }
        let vertices = gpu_vertices(data, leaf);
        let lines = data.wireframe_indices();

        let vertex_buffer = create_buffer(
            device,
            queue,
            &format!("{label} vertices"),
            bytemuck::cast_slice(&vertices),
            wgpu::BufferUsages::VERTEX,
        );
        let index_buffer = create_buffer(
            device,
            queue,
            &format!("{label} indices"),
            bytemuck::cast_slice(&data.indices),
            wgpu::BufferUsages::INDEX,
        );
        let line_buffer = create_buffer(
            device,
            queue,
            &format!("{label} wireframe"),
            bytemuck::cast_slice(&lines),
            wgpu::BufferUsages::INDEX,
        );

        Some(Self {
            vertices: vertex_buffer,
            vertex_count: vertices.len() as u32,
            indices: index_buffer,
            index_count: data.indices.len() as u32,
            lines: line_buffer,
            line_count: lines.len() as u32,
        })
    }

    /// Write new vertex positions into the existing buffer. The caller checks
    /// that the counts still match.
    fn write_vertices(&self, queue: &wgpu::Queue, data: &MeshData, leaf: bool) {
        let vertices = gpu_vertices(data, leaf);
        queue.write_buffer(&self.vertices, 0, bytemuck::cast_slice(&vertices));
    }

    fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
        pass.draw_indexed(0..self.index_count, 0, 0..1);
    }

    /// One draw call for every instance in the buffer.
    fn draw_instanced(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        instances: &wgpu::Buffer,
        count: u32,
    ) {
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        pass.set_vertex_buffer(1, instances.slice(..));
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
        pass.draw_indexed(0..self.index_count, 0, 0..count);
    }

    fn draw_lines(&self, pass: &mut wgpu::RenderPass<'_>) {
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        pass.set_index_buffer(self.lines.slice(..), wgpu::IndexFormat::Uint32);
        pass.draw_indexed(0..self.line_count, 0, 0..1);
    }

    fn draw_lines_instanced(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        instances: &wgpu::Buffer,
        count: u32,
    ) {
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        pass.set_vertex_buffer(1, instances.slice(..));
        pass.set_index_buffer(self.lines.slice(..), wgpu::IndexFormat::Uint32);
        pass.draw_indexed(0..self.line_count, 0, 0..count);
    }
}

/// The node shader fields of one material uniform: the compiled base colour,
/// the secondary colour and the procedural preview terms.
fn shader_fields(
    look: Option<crate::tree::shader::ShaderLook>,
    base: [f32; 3],
) -> ([f32; 4], [f32; 4], [f32; 4]) {
    match look {
        Some(look) => {
            let secondary = look.secondary_color.map(crate::model::srgb_to_linear);
            (
                [
                    1.0,
                    look.noise_strength,
                    look.noise_scale.max(0.05),
                    look.gradient_strength,
                ],
                [
                    look.roughness.clamp(0.0, 1.0),
                    look.translucency.clamp(0.0, 1.0),
                    look.normal_strength.clamp(0.0, 1.0),
                    look.gradient_mode,
                ],
                [secondary[0], secondary[1], secondary[2], 1.0],
            )
        }
        None => ([0.0; 4], [0.0; 4], [base[0], base[1], base[2], 0.0]),
    }
}

/// The snow colour and cover amount for the uniform.
fn snow_fields(materials: &Materials) -> ([f32; 4], f32) {
    let snow = materials.effective_snow().clamp(0.0, 1.0);
    let colour = if materials.shaders.snow.is_some() {
        materials.snow_colour()
    } else {
        // The viewport shader's own snow colour, kept exact when no snow graph
        // is set so existing renders do not change.
        [0.787, 0.848, 0.955]
    };
    ([colour[0], colour[1], colour[2], 1.0], snow)
}

fn bark_uniform(materials: &Materials, mode: DisplayMode) -> MaterialUniform {
    let look = materials.bark_shader_look();
    let bark = match &look {
        Some(look) => look.base_color.map(crate::model::srgb_to_linear),
        None => materials.linear_bark_varied(),
    };
    let (snow_tint, snow) = snow_fields(materials);
    let (shader_a, shader_b, shader_tint) = shader_fields(look, bark);
    MaterialUniform {
        color: [bark[0], bark[1], bark[2], 1.0],
        // w is the gloss: the bark shader lifts the lit side by it.
        params: [
            materials.bark_tiling.max(0.01),
            -1.0,
            mode.code(),
            materials.gloss.clamp(0.0, 1.0),
        ],
        // y is the Height slot: the bark lifts a little with height.
        extra: [0.0, materials.height.clamp(0.0, 1.0), 1.0, 0.0],
        // The bark has one material on both faces.
        back: [bark[0], bark[1], bark[2], 0.0],
        uv_rect: [0.0, 0.0, 0.0, 0.0],
        // x is bark bump, y is bark wetness.
        maps: [
            materials.bark_bump.clamp(0.0, 1.0),
            materials.bark_wetness.clamp(0.0, 1.0),
            snow,
            0.0,
        ],
        shader_a,
        shader_b,
        shader_tint,
        snow_tint,
        // z marks a tree material: the GPU season blend overrides its colour
        // and snow. Props and cards keep z 0 and stay as they are.
        detail: [1.0, 0.0, 1.0, 0.0],
        surface: [
            materials.bark_depth.clamp(0.0, 1.0),
            materials.bark_type.code(),
            0.0,
            0.0,
        ],
    }
}

fn leaf_uniform(materials: &Materials, mode: DisplayMode) -> MaterialUniform {
    let look = materials.leaf_shader_look();
    let leaves = match &look {
        Some(look) => look.base_color.map(crate::model::srgb_to_linear),
        None => materials.linear_leaves_varied(),
    };
    let translucency = match &look {
        Some(look) => look.translucency.clamp(0.0, 1.0),
        None => materials.leaf_translucency.clamp(0.0, 1.0),
    };
    let (snow_tint, snow) = snow_fields(materials);
    let (shader_a, shader_b, shader_tint) = shader_fields(look, leaves);
    MaterialUniform {
        color: [leaves[0], leaves[1], leaves[2], 1.0],
        params: [
            materials.leaf_tiling.max(0.01),
            materials.atlas_cell.map_or(-1.0, |cell| cell as f32),
            mode.code(),
            // w is the cutout threshold the leaf shader uses.
            materials.cutout.clamp(0.05, 1.0),
        ],
        // x is the Subsurface slot, y the Height slot, z Two-sided.
        extra: [
            materials.subsurface.clamp(0.0, 1.0),
            materials.height.clamp(0.0, 1.0),
            if materials.two_sided { 1.0 } else { 0.0 },
            0.0,
        ],
        back: {
            let back = if materials.back_own {
                materials.back_color.map(crate::model::srgb_to_linear)
            } else {
                leaves
            };
            [
                back[0],
                back[1],
                back[2],
                if materials.back_own { 1.0 } else { 0.0 },
            ]
        },
        uv_rect: match materials.uv_rect {
            Some(rect) if rect[2] > rect[0] && rect[3] > rect[1] => {
                [rect[0], rect[1], rect[2] - rect[0], rect[3] - rect[1]]
            }
            _ => [0.0, 0.0, 0.0, 0.0],
        },
        maps: [
            materials.leaf_normal.clamp(0.0, 2.0),
            materials.leaf_roughness.clamp(0.0, 1.0),
            snow,
            translucency,
        ],
        shader_a,
        shader_b,
        shader_tint,
        snow_tint,
        // z marks a tree material: the GPU season blend overrides the leaf
        // colour, snow and leaf density. Cards and props keep z 0.
        detail: [0.0, 0.0, 1.0, 0.0],
        surface: [
            materials.leaf_vein_depth.clamp(0.0, 1.0),
            materials.leaf_hue_variance.clamp(0.0, 1.0),
            0.0,
            0.0,
        ],
    }
}

/// White bark material for the rock props. The stone colour sits in the vertex
/// colours; `detail.y` turns on the stone mottling in the fragment shader.
fn prop_rock_uniform(mode: DisplayMode) -> MaterialUniform {
    MaterialUniform {
        color: [1.0, 1.0, 1.0, 1.0],
        params: [1.0, -1.0, mode.code(), 0.12],
        extra: [0.0, 0.0, 1.0, 0.0],
        back: [1.0, 1.0, 1.0, 0.0],
        uv_rect: [0.0, 0.0, 0.0, 0.0],
        maps: [0.0, 0.0, 0.0, 0.0],
        shader_a: [0.0; 4],
        shader_b: [0.0; 4],
        shader_tint: [1.0, 1.0, 1.0, 0.0],
        snow_tint: [0.787, 0.848, 0.955, 1.0],
        detail: [0.0, 1.0, 0.0, 0.0],
        surface: [0.0; 4],
    }
}

/// White leaf material for the grass props: the blade colours sit in the vertex
/// colours, and the leaf shader adds translucency and the baked ground shade.
fn prop_grass_uniform(mode: DisplayMode) -> MaterialUniform {
    MaterialUniform {
        color: [1.0, 1.0, 1.0, 1.0],
        params: [1.0, -1.0, mode.code(), 0.6],
        // x is subsurface scatter, z is two-sided; w 0 keeps the normal leaf
        // lighting rather than the pre-lit card path.
        extra: [0.55, 0.0, 1.0, 0.0],
        back: [1.0, 1.0, 1.0, 0.0],
        uv_rect: [0.0, 0.0, 0.0, 0.0],
        // y is leaf gloss, w is leaf translucency.
        maps: [0.0, 0.35, 0.0, 0.5],
        shader_a: [0.0; 4],
        shader_b: [0.0; 4],
        shader_tint: [1.0, 1.0, 1.0, 0.0],
        snow_tint: [0.787, 0.848, 0.955, 1.0],
        detail: [0.0; 4],
        surface: [0.0; 4],
    }
}

fn cards_uniform(mode: DisplayMode) -> MaterialUniform {
    MaterialUniform {
        color: [1.0, 1.0, 1.0, 1.0],
        params: [1.0, -2.0, mode.code(), 0.5],
        // w is 1: the image already holds its light.
        extra: [0.0, 0.0, 1.0, 1.0],
        back: [1.0, 1.0, 1.0, 0.0],
        uv_rect: [0.0, 0.0, 0.0, 0.0],
        maps: [0.0, 0.0, 0.0, 0.0],
        shader_a: [0.0; 4],
        shader_b: [0.0; 4],
        shader_tint: [1.0, 1.0, 1.0, 0.0],
        snow_tint: [0.787, 0.848, 0.955, 1.0],
        detail: [0.0; 4],
        surface: [0.0; 4],
    }
}

/// The sun's shadow view-projection: an orthographic light box fitted around
/// the part of the scene the camera can see. Sample points sit along the
/// camera's view rays at a few depths, so a close-up plant and a wide forest
/// both fill the map; the box reaches back toward the sun so casters above
/// the frame still throw their shadow into it.
fn sun_shadow_matrix(view_proj: Mat4, sun: glam::Vec3) -> Mat4 {
    let sun = if sun.length_squared() > 1e-8 {
        sun.normalize()
    } else {
        glam::Vec3::Y
    };
    let inverse = view_proj.inverse();
    if !inverse.is_finite() {
        return Mat4::IDENTITY;
    }
    let raw_eye = inverse.w_axis;
    let eye = if raw_eye.w.abs() > 1e-6 {
        raw_eye / raw_eye.w
    } else {
        raw_eye
    };
    let eye3 = eye.truncate();
    let ray_at = |x: f32, y: f32| -> glam::Vec3 {
        let p = inverse * glam::Vec4::new(x, y, 1.0, 1.0);
        if p.w.abs() < 1e-9 {
            glam::Vec3::ZERO
        } else {
            glam::Vec3::new(p.x / p.w, p.y / p.w, p.z / p.w) - eye3
        }
    };
    let forward = {
        let f = ray_at(0.0, 0.0);
        if f.length_squared() > 1e-8 {
            f.normalize()
        } else {
            glam::Vec3::NEG_Z
        }
    };
    // The light view looks down the sun ray toward the scene, from an eye
    // far back along the sun so every scene point sits in front of it.
    let up = if sun.y.abs() > 0.95 {
        glam::Vec3::Z
    } else {
        glam::Vec3::Y
    };
    let view = Mat4::look_to_rh(sun * 500.0, -sun, up);
    let mut lo = glam::Vec3::splat(f32::INFINITY);
    let mut hi = glam::Vec3::splat(f32::NEG_INFINITY);
    let add = |p: glam::Vec3, lo: &mut glam::Vec3, hi: &mut glam::Vec3| {
        let l = (view * p.extend(1.0)).truncate();
        *lo = lo.min(l);
        *hi = hi.max(l);
    };
    let depths = [0.6f32, 1.8, 4.0, 8.0, 15.0, 26.0];
    let corners = [
        (0.0f32, 0.0f32),
        (1.0, 1.0),
        (-1.0, 1.0),
        (1.0, -1.0),
        (-1.0, -1.0),
    ];
    for d in depths {
        for &(x, y) in &corners {
            let r = if x == 0.0 && y == 0.0 {
                forward
            } else {
                let raw = ray_at(x, y);
                if raw.length_squared() > 1e-8 && raw.dot(forward) > 0.0 {
                    raw.normalize()
                } else {
                    continue;
                }
            };
            add(eye3 + r * d, &mut lo, &mut hi);
        }
    }
    if !lo.is_finite() || !hi.is_finite() {
        return Mat4::IDENTITY;
    }
    let margin = 1.0;
    // Light view z is negative in front of the light, so the nearest depth is
    // -hi.z; reach 24 m back toward the sun for casters above the view.
    let near = (0.05f32).max(-hi.z - 24.0);
    let far = (-lo.z + 2.0).max(near + 4.0);
    let ortho = Mat4::orthographic_rh(
        lo.x - margin,
        hi.x + margin,
        lo.y - margin,
        hi.y + margin,
        near,
        far,
    );
    ortho * view
}

fn layout(
    device: &wgpu::Device,
    label: &str,
    entries: &[wgpu::BindGroupLayoutEntry],
) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some(label),
        entries,
    })
}

fn uniform_entry(binding: u32, visibility: wgpu::ShaderStages) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }
}

fn material_bind_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    sampler: &wgpu::Sampler,
    uniform: &wgpu::Buffer,
    view: &wgpu::TextureView,
    normal_view: &wgpu::TextureView,
    rough_view: &wgpu::TextureView,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("material bind group"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::TextureView(view),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::Sampler(sampler),
            },
            wgpu::BindGroupEntry {
                binding: 3,
                resource: wgpu::BindingResource::TextureView(normal_view),
            },
            wgpu::BindGroupEntry {
                binding: 4,
                resource: wgpu::BindingResource::TextureView(rough_view),
            },
        ],
    })
}

/// Write a new pose into an existing mesh, or report that a full upload is
/// needed because the vertex or index count changed.
fn reuse_mesh(mesh: &Option<GpuMesh>, queue: &wgpu::Queue, data: &MeshData, leaf: bool) -> bool {
    match mesh {
        Some(gpu) => {
            if gpu.vertex_count as usize == data.vertex_count()
                && gpu.index_count as usize == data.indices.len()
            {
                gpu.write_vertices(queue, data, leaf);
                true
            } else {
                false
            }
        }
        None => data.is_empty(),
    }
}

fn create_buffer(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    label: &str,
    bytes: &[u8],
    usage: wgpu::BufferUsages,
) -> wgpu::Buffer {
    let size = bytes.len().max(4) as u64;
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size,
        usage: usage | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    if !bytes.is_empty() {
        queue.write_buffer(&buffer, 0, bytes);
    }
    buffer
}

fn white_texture(device: &wgpu::Device, queue: &wgpu::Queue) -> (wgpu::Texture, wgpu::TextureView) {
    pixel_texture(device, queue, [255, 255, 255, 255], "white pixel")
}

/// One flat normal pixel: a normal that points straight out of the surface.
fn flat_normal_texture(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
) -> (wgpu::Texture, wgpu::TextureView) {
    pixel_texture(device, queue, [128, 128, 255, 255], "flat normal pixel")
}

fn pixel_texture(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    pixel: [u8; 4],
    label: &str,
) -> (wgpu::Texture, wgpu::TextureView) {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width: 1,
            height: 1,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8UnormSrgb,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    // Fill the pixel. A new texture is zeroed, and a black texture would make
    // bark black and discard every leaf card, so an untextured tree must get
    // an opaque pixel here.
    let mut bytes = [0u8; 256];
    bytes[..4].copy_from_slice(&pixel);
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: &texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        &bytes,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(256),
            rows_per_image: Some(1),
        },
        wgpu::Extent3d {
            width: 1,
            height: 1,
            depth_or_array_layers: 1,
        },
    );
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    (texture, view)
}

fn upload_texture(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    image: &image::RgbaImage,
) -> (wgpu::Texture, wgpu::TextureView) {
    upload_texture_format(device, queue, image, wgpu::TextureFormat::Rgba8UnormSrgb)
}

/// Upload a data map, such as a normal or roughness map, without sRGB decode.
fn upload_linear_texture(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    image: &image::RgbaImage,
) -> (wgpu::Texture, wgpu::TextureView) {
    upload_texture_format(device, queue, image, wgpu::TextureFormat::Rgba8Unorm)
}

fn upload_texture_format(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    image: &image::RgbaImage,
    format: wgpu::TextureFormat,
) -> (wgpu::Texture, wgpu::TextureView) {
    let width = image.width().max(1);
    let height = image.height().max(1);
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("material texture"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });

    let raw = image.as_raw();
    let unpadded = width as usize * 4;
    let padded = unpadded.div_ceil(256) * 256;
    let mut data = vec![0u8; padded * height as usize];
    for row in 0..height as usize {
        let src = row * unpadded;
        let dst = row * padded;
        data[dst..dst + unpadded].copy_from_slice(&raw[src..src + unpadded]);
    }

    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: &texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        &data,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(padded as u32),
            rows_per_image: Some(height),
        },
        wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
    );

    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    (texture, view)
}

fn create_targets(device: &wgpu::Device, size: [u32; 2]) -> (wgpu::TextureView, wgpu::TextureView) {
    let color = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("grove viewport color"),
        size: wgpu::Extent3d {
            width: size[0].max(1),
            height: size[1].max(1),
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: COLOR_FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });
    let depth = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("grove viewport depth"),
        size: wgpu::Extent3d {
            width: size[0].max(1),
            height: size[1].max(1),
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: DEPTH_FORMAT,
        // Binding as well as drawing: the AO pass reads this depth buffer.
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });
    (
        color.create_view(&wgpu::TextureViewDescriptor::default()),
        depth.create_view(&wgpu::TextureViewDescriptor::default()),
    )
}

/// Clip every grid line to the view frustum. Both ends of the result land
/// inside the viewport, so the line rasterizer only ever sees ordinary screen
/// coordinates.
fn clip_grid(lines: &[GridVertex], view_proj: Mat4) -> Vec<GridVertex> {
    let mut out = Vec::with_capacity(lines.len());
    for pair in lines.chunks_exact(2) {
        let a = glam::Vec3::from(pair[0].position);
        let b = glam::Vec3::from(pair[1].position);
        if let Some((a, b)) = clip_segment(a, b, view_proj) {
            out.push(GridVertex {
                position: a.to_array(),
                color: pair[0].color,
            });
            out.push(GridVertex {
                position: b.to_array(),
                color: pair[1].color,
            });
        }
    }
    out
}

/// Clip one world-space segment to the six frustum planes in clip space and
/// return the visible part as world-space ends.
///
/// A grid line that runs behind the camera crosses the near plane. The clipped
/// end then projects to a screen coordinate far outside the viewport, and the
/// line rasterizer fills a large polygon instead of a line: that is the grey
/// shape on the ground. Clipping to the whole frustum keeps both ends inside
/// the viewport, so the artifact cannot happen at any window size.
fn clip_segment(a: glam::Vec3, b: glam::Vec3, view_proj: Mat4) -> Option<(glam::Vec3, glam::Vec3)> {
    let ca = view_proj * a.extend(1.0);
    let cb = view_proj * b.extend(1.0);
    // Each plane keeps the half-space where dot(clip, plane) >= 0.
    let planes = [
        glam::Vec4::new(0.0, 0.0, 1.0, 0.0),  // near: z >= 0
        glam::Vec4::new(0.0, 0.0, -1.0, 1.0), // far: z <= w
        glam::Vec4::new(1.0, 0.0, 0.0, 1.0),  // left: x >= -w
        glam::Vec4::new(-1.0, 0.0, 0.0, 1.0), // right: x <= w
        glam::Vec4::new(0.0, 1.0, 0.0, 1.0),  // bottom: y >= -w
        glam::Vec4::new(0.0, -1.0, 0.0, 1.0), // top: y <= w
    ];
    let mut t0 = 0.0_f32;
    let mut t1 = 1.0_f32;
    for plane in planes {
        let da = plane.dot(ca);
        let db = plane.dot(cb);
        if da < 0.0 && db < 0.0 {
            return None;
        }
        if da < 0.0 {
            t0 = t0.max(da / (da - db));
        } else if db < 0.0 {
            t1 = t1.min(da / (da - db));
        }
        if t0 > t1 {
            return None;
        }
    }
    Some((a.lerp(b, t0), a.lerp(b, t1)))
}

fn grid_vertices(half_extent: i32, step: f32) -> Vec<GridVertex> {
    let mut out = Vec::new();
    let limit = half_extent as f32 * step;
    for i in -half_extent..=half_extent {
        let coordinate = i as f32 * step;
        let major = i % 5 == 0;
        let base = if major { 0.27 } else { 0.19 };

        // Lines that run along Z.
        let color = if i == 0 {
            [0.42, 0.30, 0.26, 1.0]
        } else {
            [base, base * 1.05, base * 1.05, 1.0]
        };
        out.push(GridVertex {
            position: [coordinate, 0.0, -limit],
            color,
        });
        out.push(GridVertex {
            position: [coordinate, 0.0, limit],
            color,
        });

        // Lines that run along X.
        let color = if i == 0 {
            [0.26, 0.32, 0.42, 1.0]
        } else {
            [base, base * 1.05, base * 1.05, 1.0]
        };
        out.push(GridVertex {
            position: [-limit, 0.0, coordinate],
            color,
        });
        out.push(GridVertex {
            position: [limit, 0.0, coordinate],
            color,
        });
    }
    out
}

pub const SHADER: &str = r#"
struct Camera {
    view_proj: mat4x4<f32>,
    // xyz sun direction, w light on/off.
    light_dir: vec4<f32>,
    // rgb sun colour times intensity, w sun softness.
    sun: vec4<f32>,
    // rgb ambient colour times intensity, w sky brightness.
    ambient: vec4<f32>,
    // rgb ground bounce colour, w shadow strength.
    bounce: vec4<f32>,
    // rgb fog colour, w fog density.
    fog: vec4<f32>,
    // x exposure multiplier, y contrast, z gamma, w saturation.
    tone: vec4<f32>,
    // rgb sky zenith, w backdrop code (0 sky gradient, 1 studio, 2 dark).
    sky_top: vec4<f32>,
    // rgb sky horizon, w shadow softness.
    sky_horizon: vec4<f32>,
    // xyz camera position, w light shafts strength.
    camera_pos: vec4<f32>,
    // The view ray of screen ndc (0, 0), then the ray steps along ndc.x and
    // ndc.y: the sky uses them to follow the real horizon.
    sky_ray: array<vec4<f32>, 3>,
    // x light shaft strength, y beam length in metres, z beam width in metres.
    shaft: vec4<f32>,
    // rgb light shaft beam colour.
    shaft_colour: vec4<f32>,
    // World space to the sun shadow clip space.
    light_view_proj: mat4x4<f32>,
    // x shadow strength, y shadow softness, z one shadow texel, w 1 when the
    // shadow map holds this frame's casters.
    shadow: vec4<f32>,
    // x fog base height, y height falloff metres, z fog distance metres.
    fog_shape: vec4<f32>,
};

struct Material {
    color: vec4<f32>,
    params: vec4<f32>,
    // x: Subsurface slot, y: Height slot, z: Two-sided tick.
    extra: vec4<f32>,
    // rgb: the back material, w: 1 when the back has its own colour.
    back: vec4<f32>,
    // xy: the corner of a free UV rectangle, zw: its size. Zero size: none.
    uv_rect: vec4<f32>,
    // x: leaf normal map strength, y: leaf roughness map strength,
    // z: snow or frost amount.
    maps: vec4<f32>,
    // x: node shader active, y: noise strength, z: noise scale, w: gradient strength.
    shader_a: vec4<f32>,
    // x: graph roughness, y: graph translucency, z: normal strength, w: gradient mode.
    shader_b: vec4<f32>,
    // rgb: graph secondary colour.
    shader_tint: vec4<f32>,
    // rgb: snow colour, w: snow cover multiplier.
    snow_tint: vec4<f32>,
    // x: procedural surface detail (1 for bark and rock, 0 for leaves).
    detail: vec4<f32>,
    // Leaves: x vein depth, y hue variance. Bark: x bark depth, y bark type.
    surface: vec4<f32>,
};

struct ForestWind {
    a: vec4<f32>,
    b: vec4<f32>,
    c: vec4<f32>,
    // Season blend carried in the same uniform as the wind. rgb fields are
    // effective sRGB colours; the alpha of the leaf rows is the season leaf
    // density and the alpha of the bark rows the snow amount.
    s_leaf_from: vec4<f32>,
    s_leaf_to: vec4<f32>,
    s_bark_from: vec4<f32>,
    s_bark_to: vec4<f32>,
    // x: 0..1 amount, y: 1 when the blend overrides the material colours,
    // snow and leaf density.
    s_blend: vec4<f32>,
};

@group(0) @binding(0) var<uniform> camera: Camera;
@group(0) @binding(1) var<uniform> forest_wind: ForestWind;
@group(1) @binding(0) var<uniform> material: Material;
@group(1) @binding(1) var material_texture: texture_2d<f32>;
@group(1) @binding(2) var material_sampler: sampler;
@group(1) @binding(3) var normal_map: texture_2d<f32>;
@group(1) @binding(4) var roughness_map: texture_2d<f32>;
@group(0) @binding(2) var shadow_map: texture_2d<f32>;

// The sun shadow map stores linear light depth packed into the red and green
// channels of an 8-bit colour target (16 bits over the light box), so the same
// map works on the desktop build and on the browser WebGL2 build, which
// cannot read depth textures.
fn pack_shadow_depth(depth: f32) -> vec4<f32> {
    let v = clamp(depth, 0.0, 1.0) * 65535.0;
    let hi = floor(v / 256.0);
    let lo = v - hi * 256.0;
    return vec4<f32>(hi / 255.0, lo / 255.0, 0.0, 1.0);
}

fn unpack_shadow_depth(texel: vec2<f32>) -> f32 {
    return (texel.x * 255.0 * 256.0 + texel.y * 255.0) / 65535.0;
}

// How much sun reaches a world point: 1 in full sun and less inside the
// shadow of any caster. The normal lifts the sample off its own surface and
// the softness control spaces the nine filter taps further apart.
fn sun_shadow(world: vec3<f32>, normal: vec3<f32>, offset: f32) -> f32 {
    if (camera.shadow.w < 0.5 || camera.light_dir.w < 0.5) {
        return 1.0;
    }
    let n = normalize(normal);
    let sun = normalize(camera.light_dir.xyz);
    let p = world + n * offset + sun * 0.015;
    let clip = camera.light_view_proj * vec4<f32>(p, 1.0);
    if (clip.w <= 1e-6) {
        return 1.0;
    }
    let ndc = clip.xyz / clip.w;
    let uv = ndc.xy * 0.5 + 0.5;
    if (uv.x < 0.0 || uv.x > 1.0 || uv.y < 0.0 || uv.y > 1.0 || ndc.z <= 0.0 || ndc.z >= 1.0) {
        return 1.0;
    }
    let dims = vec2<i32>(textureDimensions(shadow_map));
    let limit = dims - vec2<i32>(1);
    let centre = vec2<i32>(uv * vec2<f32>(dims));
    let step = 1 + i32(camera.shadow.y * 2.5);
    let grazing = 1.0 - clamp(dot(n, sun), 0.0, 1.0);
    let bias = 0.0014 + 0.005 * grazing * grazing;
    var lit = 0.0;
    for (var y = -1; y <= 1; y = y + 1) {
        for (var x = -1; x <= 1; x = x + 1) {
            let at = clamp(centre + vec2<i32>(x, y) * step, vec2<i32>(0), limit);
            let stored = unpack_shadow_depth(textureLoad(shadow_map, at, 0).rg);
            if (ndc.z <= stored + bias) {
                lit = lit + 1.0;
            }
        }
    }
    return mix(1.0, lit / 9.0, camera.shadow.x);
}

// One tap of the shadow map, for each step of the light shaft march: the air
// sample is lit only where nothing stands between it and the sun.
fn sun_ray_open(world: vec3<f32>) -> f32 {
    if (camera.shadow.w < 0.5) {
        return 1.0;
    }
    let clip = camera.light_view_proj * vec4<f32>(world, 1.0);
    if (clip.w <= 1e-6) {
        return 1.0;
    }
    let ndc = clip.xyz / clip.w;
    let uv = ndc.xy * 0.5 + 0.5;
    if (uv.x < 0.0 || uv.x > 1.0 || uv.y < 0.0 || uv.y > 1.0 || ndc.z <= 0.0 || ndc.z >= 1.0) {
        return 1.0;
    }
    let dims = vec2<i32>(textureDimensions(shadow_map));
    let at = clamp(vec2<i32>(uv * vec2<f32>(dims)), vec2<i32>(0), dims - vec2<i32>(1));
    let stored = unpack_shadow_depth(textureLoad(shadow_map, at, 0).rg);
    return select(0.0, 1.0, ndc.z <= stored + 0.006);
}

struct MeshIn {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) color: vec3<f32>,
    @location(14) shade: f32,
};

struct MeshOut {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) normal: vec3<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) height: f32,
    @location(3) color: vec3<f32>,
    @location(4) world: vec3<f32>,
    @location(5) shade: f32,
    // The LOD crossfade weight is one value per instance, so it passes from
    // the vertex to the fragment stage flat: interpolating a constant varying
    // can round past -1 or 1 on some rasterizers and leak or drop a whole
    // fragment at the end of a fade.
    @location(6) @interpolate(flat) fade: f32,
};

// LOD crossfade dissolve. `fade` is the signed weight from the instance
// data: positive keeps pixels whose noise is below the weight (the outgoing
// tree), negative keeps pixels whose noise is above 1 - |weight| (the
// incoming partner). The two masks never overlap and cover every pixel
// between them, so the two LODs blend over the band without changing the
// draw-call count: each is still one instanced call per material part. The
// noise is interleaved gradient noise in framebuffer pixels, so the dissolve
// has no visible pattern at any weight.
fn lod_visible(fade: f32, frag: vec2<f32>) -> bool {
    if (fade >= 1.0) {
        return true;
    }
    if (fade <= -1.0) {
        return false;
    }
    let noise = fract(52.9829189 * fract(dot(frag, vec2<f32>(0.06711056, 0.00583715))));
    if (fade >= 0.0) {
        return noise < fade;
    }
    return noise > 1.0 + fade;
}

// GPU season blend. The wind uniform carries the from and to season looks
// (effective sRGB colours, leaf density and snow) and a 0..1 amount, so leaf
// colour, leaf drop and snow mix per frame without a mesh rebuild or upload.
// The sRGB curve matches `srgb_to_linear` in src/tree/model.rs.
fn season_srgb_to_linear(c: vec3<f32>) -> vec3<f32> {
    let lo = c / 12.92;
    let hi = pow((c + 0.055) / 1.055, vec3<f32>(2.4));
    return select(hi, lo, c <= vec3<f32>(0.04045));
}

fn season_active() -> bool {
    return forest_wind.s_blend.y > 0.5;
}

fn season_t() -> f32 {
    return clamp(forest_wind.s_blend.x, 0.0, 1.0);
}

fn season_leaf_colour() -> vec3<f32> {
    let mixed = mix(forest_wind.s_leaf_from.rgb, forest_wind.s_leaf_to.rgb, season_t());
    return season_srgb_to_linear(clamp(mixed, vec3<f32>(0.0), vec3<f32>(1.0)));
}

fn season_bark_colour() -> vec3<f32> {
    let mixed = mix(forest_wind.s_bark_from.rgb, forest_wind.s_bark_to.rgb, season_t());
    return season_srgb_to_linear(clamp(mixed, vec3<f32>(0.0), vec3<f32>(1.0)));
}

fn season_snow() -> f32 {
    return clamp(mix(forest_wind.s_bark_from.a, forest_wind.s_bark_to.a, season_t()), 0.0, 1.0);
}

// Leaf drop: the same interleaved gradient noise as the LOD dissolve, in
// framebuffer pixels. A leaf fragment stays while the noise is below the
// blended leaf density, so the count follows the mix every frame.
fn season_visible(frag: vec2<f32>) -> bool {
    if (!season_active()) {
        return true;
    }
    let keep = clamp(mix(forest_wind.s_leaf_from.a, forest_wind.s_leaf_to.a, season_t()), 0.0, 1.0);
    if (keep >= 1.0) {
        return true;
    }
    if (keep <= 0.0) {
        return false;
    }
    let noise = fract(52.9829189 * fract(dot(frag, vec2<f32>(0.06711056, 0.00583715))));
    return noise < keep;
}

// The wind constants, the gust and the bend formula follow `src/wind.rs`:
// the CPU forest pose, the software preview, the engine shaders and this
// vertex shader all use the same maths.
const TIP_TRAVEL: f32 = 0.55;
const FLUTTER: f32 = 0.07;
const TRUNK_TRAVEL: f32 = 0.03;
const ARC_DIP: f32 = 0.12;
const SIDE_SHARE: f32 = 0.35;
const GUST_TRAVEL: f32 = 1.5;
const WIND_TAU: f32 = 6.283185307179586;

fn wind_gust_at(time: f32, phase: f32) -> f32 {
    let pulse = sin(time * forest_wind.c.z * forest_wind.c.w * 0.6 + phase * 0.7);
    let ripple = sin(time * forest_wind.c.z * forest_wind.c.w * 1.35 + phase * 1.9);
    return max(1.0 + forest_wind.b.x * (0.65 * pulse + 0.35 * ripple), 0.0);
}

fn wind_travel_gust(origin: vec2<f32>, seed: f32, time: f32) -> f32 {
    let strength = forest_wind.b.z;
    let speed = forest_wind.c.x;
    if (strength <= 0.0 || speed <= 0.0) {
        return 0.0;
    }
    let length = max(forest_wind.b.w, 0.1);
    let dir = forest_wind.a.xy;
    let along = origin.x * dir.x + origin.y * dir.y;
    let across = -origin.x * dir.y + origin.y * dir.x;
    let turns = (along - max(time, 0.0) * speed) / length;
    let k = WIND_TAU;
    let bow = sin(across / length * k * 0.5);
    let wave = 0.62 * sin(k * turns + 0.25 * k * seed + 0.35 * bow)
        + 0.26 * sin(0.57 * k * turns - 1.3 - 0.21 * bow)
        + 0.12 * sin(2.3 * k * turns + 0.7 + 0.43 * k * seed);
    let gate = clamp((wave - 0.25) / 0.65, 0.0, 1.0);
    return strength * gate * gate * (3.0 - 2.0 * gate);
}

fn wind_leaf_grain(position: vec3<f32>, phase: f32) -> f32 {
    let a = position.x * 3.1 + position.y * 5.7 + position.z * 2.3;
    let b = -1.7 * position.x + 4.3 * position.y + 6.1 * position.z;
    return 0.5 * (sin(a * 4.0 + phase * 2.0) + sin(b * 4.0 - phase * 1.3));
}

// One vertex with the per-instance data of its tree.
struct InstancedIn {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) color: vec3<f32>,
    @location(4) wind_a: vec4<f32>,
    @location(5) wind_b: vec4<f32>,
    @location(6) leaf: f32,
    @location(7) row0: vec4<f32>,
    @location(8) row1: vec4<f32>,
    @location(9) row2: vec4<f32>,
    @location(10) tint_seed: vec4<f32>,
    @location(11) place: vec4<f32>,
    @location(12) shape: vec4<f32>,
    @location(13) shape2: vec4<f32>,
    @location(14) shade: f32,
};

@vertex
fn mesh_vs(in: MeshIn) -> MeshOut {
    let lifted = in.position + normalize(in.normal) * snow_thickness(in.normal, in.position, vertex_snow());
    var out: MeshOut;
    out.clip_position = camera.view_proj * vec4<f32>(lifted, 1.0);
    out.normal = in.normal;
    out.uv = in.uv;
    out.height = in.position.y;
    out.color = in.color;
    out.world = lifted;
    out.shade = in.shade;
    out.fade = 1.0;
    return out;
}

// The per-tree shape variation, applied to a rest position before the
// instance transform: height and width scale, a slow twist about Y, a lean of
// the top and a lump that changes the branch spread.
fn shape_position(local: vec3<f32>, in: InstancedIn) -> vec3<f32> {
    let h_ref = max(in.shape2.w, 0.25);
    let h = local.y / h_ref;
    var q = local;
    q.y *= in.shape.x;
    let angle = in.shape.z * h;
    let cs = cos(angle);
    let sn = sin(angle);
    let turned = vec2<f32>(q.x * cs - q.z * sn, q.x * sn + q.z * cs);
    q.x = turned.x;
    q.z = turned.y;
    let lift = clamp(h, 0.0, 1.3);
    let lump = 1.0 + in.shape2.y * sin(h * in.shape2.z + in.tint_seed.w * WIND_TAU) * clamp(h, 0.0, 1.0);
    let spread = in.shape.y * lump;
    q.x *= spread;
    q.z *= spread;
    let lean = lift * lift;
    q.x += in.shape.w * h_ref * lean;
    q.z += in.shape2.x * h_ref * lean;
    return q;
}

struct InstancedPose {
    world_rest: vec3<f32>,
    normal: vec3<f32>,
    offset: vec3<f32>,
};

// The whole instanced wind pose: rest position and normal in world space and
// the wind offset. The forest, the single tree and the GPU wind tests all
// follow this one function, which follows `src/wind.rs`.
fn instanced_pose(in: InstancedIn) -> InstancedPose {
    let local = shape_position(in.position, in);
    let world_rest = vec3<f32>(
        dot(in.row0.xyz, local) + in.row0.w,
        dot(in.row1.xyz, local) + in.row1.w,
        dot(in.row2.xyz, local) + in.row2.w,
    );
    let local_pivot = shape_position(in.wind_b.xyz, in);
    let pivot_world = vec3<f32>(
        dot(in.row0.xyz, local_pivot) + in.row0.w,
        dot(in.row1.xyz, local_pivot) + in.row1.w,
        dot(in.row2.xyz, local_pivot) + in.row2.w,
    );
    let normal_world = vec3<f32>(
        dot(in.row0.xyz, in.normal),
        dot(in.row1.xyz, in.normal),
        dot(in.row2.xyz, in.normal),
    );
    let dir = vec2<f32>(forest_wind.a.x, forest_wind.a.y);
    let dir3 = vec3<f32>(dir.x, 0.0, dir.y);
    let side3 = vec3<f32>(-dir.y, 0.0, dir.x);
    let strength = forest_wind.a.z;
    let trunk_strength = forest_wind.a.w;
    let wind_speed = forest_wind.c.z;
    let time = forest_wind.c.y;
    var offset = vec3<f32>(0.0);
    if (strength > 0.0) {
        let tree_gust = 1.0 + GUST_TRAVEL * wind_travel_gust(in.place.xy, in.tint_seed.w, time);
        // Trunk lean: the whole tree, no branch phase.
        let trunk = clamp(in.wind_b.w, 0.0, 1.0);
        if (trunk > 0.0 && trunk_strength > 0.0) {
            let gust = wind_gust_at(time, 0.0) * tree_gust;
            let wave = sin(time * wind_speed * 1.15);
            let lateral = cos(time * wind_speed * 0.83);
            let lean = TRUNK_TRAVEL * trunk * strength * gust * trunk_strength;
            offset += dir3 * (wave * lean) + side3 * (lateral * lean * SIDE_SHARE);
        }
        // Branch sway: its own phase, weight and zone response.
        let phase = in.wind_a.y;
        let sway = clamp(in.wind_a.x, 0.0, 1.0) * clamp(in.wind_a.z, 0.0, 1.0) * strength;
        if (sway > 0.0) {
            let gust = wind_gust_at(time, phase) * tree_gust;
            let wave = sin(time * wind_speed * 1.15 + phase);
            let lateral = cos(time * wind_speed * 0.83 + phase * 1.7);
            let amplitude = TIP_TRAVEL * sway * gust;
            offset += dir3 * (wave * amplitude) + side3 * (lateral * amplitude * SIDE_SHARE);
            let lever = world_rest - pivot_world;
            let arm_len = length(lever);
            if (arm_len > 1e-4) {
                let arm = length(vec2<f32>(lever.x, lever.z));
                offset.y -= arm / arm_len * amplitude * ARC_DIP * abs(wave);
            }
            if (in.leaf > 0.5) {
                let flutter_response = clamp(in.wind_a.w, 0.0, 1.0);
                let flutter_strength = forest_wind.b.y;
                if (flutter_strength > 0.0 && flutter_response > 0.0) {
                    let grain = wind_leaf_grain(world_rest, phase);
                    let flutter = sin(time * wind_speed * 4.2 + phase * 2.3 + grain * 3.0);
                    let amount = flutter * FLUTTER * gust * sway * flutter_response * flutter_strength;
                    offset += (dir3 + side3 * 0.4) * amount;
                    offset.y += amount * 0.6;
                }
            }
        }
    }
    var pose: InstancedPose;
    pose.world_rest = world_rest;
    pose.normal = normal_world;
    pose.offset = offset;
    return pose;
}

// Instanced vertex shader for the forest and the single tree. It places each
// tree with the instance transform and its shape variation, tints it, and
// bends it in the wind on the GPU from the tree's own ground position and
// seed, so one draw call draws every copy of a species and LOD.
@vertex
fn mesh_instanced_vs(in: InstancedIn) -> MeshOut {
    let pose = instanced_pose(in);
    // Snow thickens the mesh on its upward faces before the wind offset, so
    // the crust moves with the branch.
    let snow = vertex_snow();
    let snow_dir = normalize(pose.normal);
    let world = pose.world_rest
        + snow_dir * snow_thickness(pose.normal, pose.world_rest, snow)
        + pose.offset;
    var out: MeshOut;
    out.clip_position = camera.view_proj * vec4<f32>(world, 1.0);
    out.normal = pose.normal;
    out.uv = in.uv;
    out.height = pose.world_rest.y;
    out.color = in.color * in.tint_seed.rgb;
    out.world = world;
    out.shade = in.shade;
    out.fade = in.place.w;
    return out;
}

// The sun shadow pass: the same vertex positions as the scene pass, written
// as packed light-space depth. Leaf cards cast their blade outline, so a
// split monstera leaf throws a split shadow.
struct ShadowOut {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) depth: f32,
};

@vertex
fn shadow_vs(in: MeshIn) -> ShadowOut {
    let clip = camera.light_view_proj * vec4<f32>(in.position, 1.0);
    var out: ShadowOut;
    out.clip_position = clip;
    out.depth = clip.z / clip.w;
    return out;
}

@vertex
fn shadow_instanced_vs(in: InstancedIn) -> ShadowOut {
    let pose = instanced_pose(in);
    let clip = camera.light_view_proj * vec4<f32>(pose.world_rest + pose.offset, 1.0);
    var out: ShadowOut;
    out.clip_position = clip;
    out.depth = clip.z / clip.w;
    return out;
}

@fragment
fn shadow_fs(in: ShadowOut) -> @location(0) vec4<f32> {
    return pack_shadow_depth(in.depth);
}

// One pixel per mesh vertex: x is the vertex index inside a 4096 wide row,
// y is the row plus 64 rows per instance. The tests read this target back to
// hold the instanced shader's world position for every vertex to the CPU
// reference pose, and to check the per-tree shape variation.
struct DebugWorldOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec4<f32>,
};

@vertex
fn mesh_instanced_debug_vs(
    in: InstancedIn,
    @builtin(vertex_index) vertex_index: u32,
    @builtin(instance_index) instance_index: u32,
) -> DebugWorldOut {
    let pose = instanced_pose(in);
    let x = vertex_index % 4096u;
    let y = vertex_index / 4096u + instance_index * 64u;
    var out: DebugWorldOut;
    out.clip = vec4<f32>(
        2.0 * (f32(x) + 0.5) / 4096.0 - 1.0,
        1.0 - 2.0 * (f32(y) + 0.5) / 256.0,
        0.0,
        1.0,
    );
    out.world = vec4<f32>(pose.world_rest + pose.offset, 1.0);
    return out;
}

@fragment
fn mesh_world_fs(in: DebugWorldOut) -> @location(0) vec4<f32> {
    return in.world;
}

// Encode linear light for an Rgba8Unorm target, which egui treats as sRGB.
fn encode(color: vec3<f32>) -> vec3<f32> {
    return pow(max(color, vec3<f32>(0.0)), vec3<f32>(1.0 / 2.2));
}

fn shade(base: vec3<f32>, normal: vec3<f32>, front: bool) -> vec3<f32> {
    var n = normalize(normal);
    if (!front) {
        n = -n;
    }
    let light = normalize(camera.light_dir.xyz);
    let diffuse = max(dot(n, light), 0.0) * camera.light_dir.w;
    let sky = 0.55 + 0.35 * clamp(n.y, -1.0, 1.0);
    return base * (camera.sun.rgb * diffuse * 0.85 + camera.ambient.rgb * sky * 0.45);
}

// Optical depth of the height fog along the ray from `eye` to `point`.
// Density decays with height: density(h) = density0 * exp(-(h - h0) / falloff).
// The ray is integrated over at most fog_distance metres, so a point beyond
// the fog layer keeps the veil reached at its far edge. This is the one WGSL
// copy of the CPU formula in Look::fog_optical_depth (src/tree/look.rs).
fn fog_optical_depth(eye: vec3<f32>, point: vec3<f32>) -> f32 {
    let density = camera.fog.w;
    if (density <= 0.0) {
        return 0.0;
    }
    let delta = point - eye;
    let raw = length(delta);
    if (raw <= 1e-5 || raw != raw) {
        return 0.0;
    }
    let falloff = max(camera.fog_shape.y, 0.1);
    let dist = min(max(camera.fog_shape.z, 0.1), raw);
    let dir_y = delta.y / raw;
    let dy = dir_y * dist;
    let rho0 = density * exp(-(eye.y - camera.fog_shape.x) / falloff);
    var depth = rho0 * dist;
    if (abs(dy) > 1e-3) {
        let k = dy / max(dist, 1e-4);
        depth = rho0 * falloff * (1.0 - exp(-dy / falloff)) / k;
    }
    return max(depth, 0.0);
}

// The fog colour along a view ray: the look fog colour, warmed toward the sun
// with a forward-scatter lobe (pow 6, 0.55 strength). Mirrors
// Look::fog_colour_at in src/tree/look.rs.
fn fog_colour_at(direction: vec3<f32>) -> vec3<f32> {
    let len = length(direction);
    var dir = vec3<f32>(0.0, 0.0, 1.0);
    if (len > 1e-5) {
        dir = direction / len;
    }
    let sun_light = max(camera.sun.rgb, vec3<f32>(0.0));
    let peak = max(max(sun_light.x, sun_light.y), max(sun_light.z, 0.001));
    let hue = clamp(sun_light / peak, vec3<f32>(0.0), vec3<f32>(1.0));
    let s = normalize(camera.light_dir.xyz);
    let toward = max(dot(dir, s), 0.0);
    let warm = pow(toward, 6.0) * 0.55;
    let base = clamp(camera.fog.rgb, vec3<f32>(0.0), vec3<f32>(1.0));
    let warm_target = clamp((base * 0.35 + hue * 0.65) * 1.08, vec3<f32>(0.0), vec3<f32>(1.0));
    return clamp(base + (warm_target - base) * warm, vec3<f32>(0.0), vec3<f32>(1.0));
}

// Apply the look grade to lit linear light and encode it for the sRGB target:
// exposure, contrast around mid grey, saturation, height fog along the view
// ray and gamma. The same steps as `PreviewLight::finish` in src/tree/look.rs.
fn finish(color: vec3<f32>, world: vec3<f32>) -> vec3<f32> {
    var c = max(color, vec3<f32>(0.0)) * camera.tone.x;
    c = max((c - vec3<f32>(0.18)) * camera.tone.y + vec3<f32>(0.18), vec3<f32>(0.0));
    let luma = dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
    c = max(mix(vec3<f32>(luma), c, camera.tone.w), vec3<f32>(0.0));
    if (camera.fog.w > 0.0) {
        let eye = camera.camera_pos.xyz;
        let depth = fog_optical_depth(eye, world);
        let f = clamp(1.0 - exp(-depth), 0.0, 1.0);
        // The fog colour is a look colour (sRGB), so it enters the linear
        // grade as linear light: the veil keeps the colour chosen for it.
        let fog_linear = pow(fog_colour_at(world - eye), vec3<f32>(2.2));
        c = mix(c, fog_linear, f);
    }
    return pow(c, vec3<f32>(1.0 / (2.2 * max(camera.tone.z, 0.1))));
}

// Snow crust cover on one face: a white layer that grows on flat and
// windward faces with soft, noisy edges. The threshold follows
// `season::snow_cover`; the noise makes the crust edge wander in world space
// so snow reads as a solid mass with thickness rather than white leaves.
fn snow_cover_at(n: vec3<f32>, world: vec3<f32>, snow: f32) -> f32 {
    if (snow <= 0.0) {
        return 0.0;
    }
    let up = clamp(n.y, 0.0, 1.0);
    let t = clamp((up - 0.18) / (0.85 - 0.18), 0.0, 1.0);
    let curve = t * t * (3.0 - 2.0 * t);
    // Flat faces and faces toward the wind hold more snow.
    let wind = 0.72 + 0.28 * clamp(dot(n, normalize(vec3<f32>(0.66, 0.42, 0.62))), 0.0, 1.0);
    let lumps = surface_fbm(world * 2.6 + vec3<f32>(1.3, 4.1, 2.7));
    let fine = surface_noise(world * 9.0);
    let crust = curve * clamp(snow, 0.0, 1.0) * wind * (0.72 + 0.42 * lumps);
    return clamp(smoothstep(0.08, 0.34, crust + (fine - 0.5) * 0.16), 0.0, 1.0);
}

// The snow layer on a surface: a bright white top, blue shade where the face
// turns away from the sky or sits in the canopy shadow, and a soft noisy edge.
fn snow_layer(
    base: vec3<f32>,
    normal: vec3<f32>,
    face_up: bool,
    snow: f32,
    world: vec3<f32>,
    shade: f32,
) -> vec3<f32> {
    if (snow <= 0.0) {
        return base;
    }
    var n = normalize(normal);
    if (!face_up) {
        n = -n;
    }
    let cover = clamp(snow_cover_at(n, world, snow) * material.snow_tint.w, 0.0, 1.0);
    if (cover <= 0.0) {
        return base;
    }
    let top = clamp(n.y, 0.0, 1.0);
    let white = material.snow_tint.rgb;
    let blue = vec3<f32>(0.52, 0.66, 0.94);
    // The top of the crust catches the sky and sun; its flanks and underside
    // fall into blue shade, like real snow.
    let deep = mix(blue, white, clamp(top * 0.80 + shade * 0.30, 0.0, 1.0));
    let snow_albedo = mix(white, deep, 0.55);
    return mix(base, snow_albedo, cover);
}

// The thickness snow adds to a vertex along its normal, in metres. Only
// upward-facing vertices grow; flat and windward faces grow most, and the
// depth wanders with the same world noise as the crust edge.
fn snow_thickness(normal: vec3<f32>, world: vec3<f32>, snow: f32) -> f32 {
    if (snow <= 0.0) {
        return 0.0;
    }
    let n = normalize(normal);
    let up = clamp(n.y, 0.0, 1.0);
    let t = clamp((up - 0.18) / (0.85 - 0.18), 0.0, 1.0);
    let curve = t * t * (3.0 - 2.0 * t);
    let wind = 0.72 + 0.28 * clamp(dot(n, normalize(vec3<f32>(0.66, 0.42, 0.62))), 0.0, 1.0);
    let lumps = surface_fbm(world * 2.6 + vec3<f32>(1.3, 4.1, 2.7));
    return curve * clamp(snow, 0.0, 1.0) * wind * (0.50 + 0.60 * lumps) * 0.06 * material.snow_tint.w;
}

// The snow amount the vertex shader sees: the material's own snow, or the
// season blend from the wind uniform on tree parts.
fn vertex_snow() -> f32 {
    if (material.detail.z > 0.5 && season_active()) {
        return season_snow();
    }
    return material.maps.z;
}

// A small value noise and the node shader preview. A graph compiles to a
// baked base colour, a secondary colour and the noise and gradient strengths;
// this layer shows them live in the viewport.
fn graph_hash(p: vec2<f32>) -> f32 {
    return fract(sin(dot(p, vec2<f32>(127.1, 311.7))) * 43758.5453);
}

fn graph_noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = graph_hash(i);
    let b = graph_hash(i + vec2<f32>(1.0, 0.0));
    let c = graph_hash(i + vec2<f32>(0.0, 1.0));
    let d = graph_hash(i + vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

fn graph_layer(base: vec3<f32>, uv: vec2<f32>, height: f32, normal: vec3<f32>) -> vec3<f32> {
    if (material.shader_a.x < 0.5) {
        return base;
    }
    let scale = max(material.shader_a.z, 0.05);
    let n = graph_noise(uv * scale + vec2<f32>(3.1, 7.7));
    let mode = material.shader_b.w;
    var grad = clamp(height, 0.0, 1.0);
    if (mode > 0.5 && mode < 1.5) {
        grad = clamp(length(uv - vec2<f32>(0.5)) * 2.0, 0.0, 1.0);
    } else if (mode > 1.5 && mode < 2.5) {
        grad = clamp((uv.x + uv.y) * 0.5, 0.0, 1.0);
    } else if (mode > 2.5) {
        grad = clamp(normal.y * 0.5 + 0.5, 0.0, 1.0);
    }
    let t = clamp(n * material.shader_a.y + grad * material.shader_a.w, 0.0, 1.0) * 0.8;
    return mix(base, material.shader_tint.rgb, t);
}

// Tile the texture, and cut the 4x4 atlas cell when one is chosen.
fn surface_uv(uv: vec2<f32>) -> vec2<f32> {
    let tiled = uv * material.params.x;
    // A free UV area wins over the atlas cell: it reads any rectangle of the
    // atlas, not one fixed cell.
    if (material.uv_rect.z > 0.0 && material.uv_rect.w > 0.0) {
        return material.uv_rect.xy + fract(tiled) * material.uv_rect.zw;
    }
    let cell = material.params.y;
    if (cell < 0.0) {
        return tiled;
    }
    let columns = 4.0;
    let index = vec2<f32>(cell % columns, floor(cell / columns));
    return (index + fract(tiled)) / columns;
}

// A smooth value noise in 3D, used for the bark grain and stone mottling.
fn surface_hash(p: vec3<f32>) -> f32 {
    return fract(sin(dot(p, vec3<f32>(127.1, 311.7, 74.7))) * 43758.5453);
}

fn surface_noise(p: vec3<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = surface_hash(i);
    let b = surface_hash(i + vec3<f32>(1.0, 0.0, 0.0));
    let c = surface_hash(i + vec3<f32>(0.0, 1.0, 0.0));
    let d = surface_hash(i + vec3<f32>(1.0, 1.0, 0.0));
    let e = surface_hash(i + vec3<f32>(0.0, 0.0, 1.0));
    let g = surface_hash(i + vec3<f32>(1.0, 0.0, 1.0));
    let h = surface_hash(i + vec3<f32>(0.0, 1.0, 1.0));
    let k = surface_hash(i + vec3<f32>(1.0, 1.0, 1.0));
    return mix(
        mix(mix(a, b, u.x), mix(c, d, u.x), u.y),
        mix(mix(e, g, u.x), mix(h, k, u.x), u.y),
        u.z,
    );
}

fn surface_fbm(p: vec3<f32>) -> f32 {
    return 0.55 * surface_noise(p)
        + 0.30 * surface_noise(p * 2.03 + vec3<f32>(1.7, 4.3, 2.9))
        + 0.15 * surface_noise(p * 4.11 + vec3<f32>(8.1, 2.2, 5.4));
}

// One bark sample: a plate pattern chosen by kind (0 blocky plates, 1 long
// vertical fissures, 2 horizontal rings), round knots as a raised radial swirl
// with a dark centre and the grain flowing around them, crevices that darken
// with the depth control, broad dark and light patches, pale lichen flecks and
// moss that gathers in irregular patches, densest near the foot of the plant.
// The pattern follows the tube's own around coordinate and the world height,
// so it works on every trunk and branch of every plant.
struct BarkSample {
    gain: vec3<f32>,
    ridge: f32,
    moss: f32,
    knot: f32,
    relief: f32,
    crack: f32,
}

fn bark_at(uv: vec2<f32>, height: f32, kind: f32, depth: f32) -> BarkSample {
    let around = uv.x * 6.2831853;
    let cr = cos(around);
    let sr = sin(around);
    let arc = around * 1.9;
    // A slow warp bends the ridges so they wander instead of running straight.
    let warp = surface_fbm(vec3<f32>(cr * 1.3, height * 0.45, sr * 1.3) + vec3<f32>(2.0, 1.0, 7.0));
    // Knots: sparse cells in the around/height space. Each knot has a jittered
    // centre and a radius that sets how far the grain flows around it.
    let cell_w = 1.4;
    let cell_h = 0.9;
    let kq = vec2<f32>(arc / cell_w + 0.5, height / cell_h + 0.5);
    let kc = floor(kq);
    let kf = fract(kq) - vec2<f32>(0.5);
    let kn = step(0.46, surface_hash(vec3<f32>(kc.x, kc.y, 3.0)));
    let jitter = (vec2<f32>(
        surface_hash(vec3<f32>(kc.x, kc.y, 7.1)),
        surface_hash(vec3<f32>(kc.x, kc.y, 11.3)),
    ) - vec2<f32>(0.5)) * 0.24;
    let kc_arc = (kc.x + 0.5 + jitter.x) * cell_w;
    let kc_h = (kc.y + 0.5 + jitter.y) * cell_h;
    let dx = arc - kc_arc;
    let dy = height - kc_h;
    let kd = length(vec2<f32>(dx, dy));
    let knot_radius = 0.25 + 0.11 * surface_hash(vec3<f32>(kc.x + 5.0, kc.y + 2.0, 1.0));
    let swirl = kn * exp(-kd * kd / (knot_radius * knot_radius * 3.0));
    let ang = swirl * (2.4 + 0.8 * depth);
    // Pattern coordinates rotate around the knot, so the grain and the plates
    // flow around it instead of running straight through the eye.
    let swirl_dx = dx * cos(ang) - dy * sin(ang);
    let swirl_dy = dx * sin(ang) + dy * cos(ang);
    let fp_s = kc_arc + swirl_dx;
    let fp_h = kc_h + swirl_dy;
    let pcr = cos(fp_s / 1.9);
    let psr = sin(fp_s / 1.9);
    let fine = surface_noise(vec3<f32>(pcr * 9.0, fp_h * 5.0, psr * 9.0));
    var ridge = 0.5;
    var crack = 0.0;
    if (kind > 1.5) {
        // Horizontal rings: stacked bands with dark grooves between them and
        // fine horizontal fibres.
        let band = 0.5 + 0.5 * sin(fp_h * 9.0 + warp * 3.2 + (pcr + psr) * 0.22);
        let fibre = 0.65 + 0.35 * surface_noise(vec3<f32>(pcr * 2.5, fp_h * 26.0, psr * 2.5));
        ridge = smoothstep(0.26, 0.62, band) * fibre;
        crack = (1.0 - smoothstep(0.05, 0.24, band)) * 0.9;
        // A few short vertical checks split the rings.
        let check_n = surface_noise(vec3<f32>(pcr * 4.2 + 2.0, fp_h * 0.35, psr * 4.2));
        crack = max(crack, (1.0 - smoothstep(0.0, 0.035, abs(check_n - 0.5))) * smoothstep(0.30, 0.70, ridge));
    } else if (kind > 0.5) {
        // Long vertical fissures: ridges run up the trunk with deep narrow
        // grooves between them, broken by fine vertical checks.
        let flute = surface_fbm(vec3<f32>(pcr * 5.6 + warp * 1.4, fp_h * 0.14, psr * 5.6) + vec3<f32>(1.7, 0.3, 4.1));
        ridge = smoothstep(0.40, 0.56, flute * 0.82 + fine * 0.18);
        crack = (1.0 - ridge) * 0.95;
        let check = surface_noise(vec3<f32>(pcr * 18.0 + warp * 2.0, fp_h * 0.45, psr * 18.0));
        crack = max(crack, (1.0 - smoothstep(0.0, 0.03, abs(check - 0.5))) * ridge * 0.7);
        let flake = smoothstep(0.70, 0.90, surface_noise(vec3<f32>(pcr * 2.2, fp_h * 2.6, psr * 2.2)));
        crack = max(crack, flake * 0.45);
    } else {
        // Plates: blocky slabs split by deep fissures in both directions, with
        // hairline and cross cracks across each plate.
        // Blocky plates: roughly as tall as they are wide, with deep vertical
        // fissures between blocks and horizontal splits across them.
        let block = surface_fbm(vec3<f32>(pcr * 2.0 + warp * 1.8, fp_h * 4.0, psr * 2.0 + warp * 1.8));
        let slab = surface_noise(vec3<f32>(pcr * 4.4 + warp * 1.2, fp_h * 8.0, psr * 4.4));
        ridge = smoothstep(0.44, 0.56, block * 0.72 + slab * 0.28);
        // Long vertical fissures split the plates along the trunk.
        let cross_n = surface_noise(vec3<f32>(pcr * 2.1 + 7.0, fp_h * 0.75, psr * 2.1));
        // Shorter horizontal splits cut across the plates.
        let split_n = surface_noise(vec3<f32>(pcr * 0.9 + 1.3, fp_h * 4.6, psr * 0.9 + 4.0));
        let cross = 1.0 - smoothstep(0.0, 0.030, abs(cross_n - 0.5));
        let split = 1.0 - smoothstep(0.0, 0.034, abs(split_n - 0.5));
        let hair = smoothstep(0.68, 0.86, surface_noise(vec3<f32>(pcr * 6.0, fp_h * 9.0, psr * 6.0))) * smoothstep(0.42, 0.62, ridge);
        crack = max(max(1.0 - ridge, max(cross, split)), hair * 0.7);
        let band = smoothstep(0.70, 0.88, surface_noise(vec3<f32>(pcr * 1.2 + 8.0, fp_h * 2.3, psr * 1.2))) * smoothstep(0.30, 0.55, fine);
        crack = max(crack, band * 0.35);
    }
    // Knot relief: a dark sunken eye with a raised collar and radial swirl
    // rings around it, strongest right beside the centre.
    let ka = atan2(dy, dx);
    let eye = kn * (1.0 - smoothstep(knot_radius * 0.12, knot_radius * 0.44, kd));
    let collar = kn * smoothstep(knot_radius * 0.46, knot_radius * 0.82, kd) * (1.0 - smoothstep(knot_radius * 0.84, knot_radius * 1.58, kd));
    let rings = kn * exp(-kd * kd / (knot_radius * knot_radius * 1.4)) * (0.5 + 0.5 * sin(ka * 4.0 + kd * 46.0 - 1.0));
    let knot = kn * clamp(eye + collar * 0.75 + rings * 0.35, 0.0, 1.0);
    // Dark and light patches across the whole trunk.
    let blotch = surface_fbm(vec3<f32>(cr * 1.1, height * 0.32, sr * 1.1) + vec3<f32>(5.0, 2.0, 1.0));
    var gain = mix(vec3<f32>(0.46, 0.41, 0.36), vec3<f32>(1.72, 1.52, 1.24), ridge);
    gain *= mix(vec3<f32>(0.80, 0.78, 0.75), vec3<f32>(1.18, 1.12, 1.02), smoothstep(0.30, 0.72, blotch));
    // Crevices darken with the bark depth control: deep grooves go to a dark
    // brown while the plate faces keep their body in direct sun.
    let crevice = clamp(crack, 0.0, 1.0);
    gain *= 1.0 - (0.26 + 0.62 * depth) * crevice;
    gain *= 1.0 - 0.88 * eye;
    gain *= 1.0 + 0.40 * collar + 0.26 * rings;
    // Spiral rings flow around the knot so the swirl reads on the trunk.
    let spiral = kn * swirl * (0.5 + 0.5 * sin(ka * 3.0 + kd * 42.0 + 1.4));
    gain *= 1.0 + 0.42 * spiral;
    // A dark fold around the knot collar where the bark tucks inward.
    gain *= 1.0 - 0.30 * kn * smoothstep(knot_radius * 0.40, knot_radius * 0.55, kd) * (1.0 - smoothstep(knot_radius * 0.55, knot_radius * 0.72, kd));
    // Pale lichen flecks sit on the plates between the furrows.
    let fleck = smoothstep(0.76, 0.90, surface_noise(vec3<f32>(cr * 3.8 + 2.0, height * 2.3, sr * 3.8))) * ridge;
    gain = mix(gain, vec3<f32>(0.80, 0.84, 0.72), fleck * 0.30);
    // Moss gathers in irregular patches, densest near the damp foot.
    let moss_field = surface_fbm(vec3<f32>(cr * 2.6 + 4.0, height * 2.1, sr * 2.6) + vec3<f32>(7.0, 3.0, 1.0));
    let foot = clamp(1.0 - height / 2.3, 0.0, 1.0);
    let moss_lo = 0.58 - 0.16 * foot;
    let moss_hi = 0.78 - 0.14 * foot;
    let moss = smoothstep(moss_lo, moss_hi, moss_field) * (0.16 + 0.84 * foot) * (0.50 + 0.50 * (1.0 - ridge));
    // Furrows and cracks never go black, even at full depth.
    gain = max(gain, vec3<f32>(0.16, 0.145, 0.13));
    let relief = clamp(ridge * 0.92 + collar * 0.62 + rings * 0.34 + spiral * 0.26 - eye * 1.20 - crevice * 0.30, 0.0, 1.0);
    var result: BarkSample;
    result.gain = gain;
    result.ridge = ridge;
    result.moss = moss;
    result.knot = knot;
    result.relief = relief;
    result.crack = crevice;
    return result;
}

@fragment
fn mesh_fs(in: MeshOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    // The discard waits until the shading is done: an early discard removes
    // lanes from the quad, which changes texture mip selection and normal-map
    // derivatives on the kept lanes and would make a faded pixel differ from
    // the same pixel drawn whole. Shading first keeps every kept pixel
    // identical to the hard-switch frame.
    let visible = lod_visible(in.fade, in.clip_position.xy);
    let mode = material.params.z;
    if (mode > 1.5 && mode < 2.5) {
        if (!visible) { discard; }
        return vec4<f32>(normalize(in.normal) * 0.5 + vec3<f32>(0.5), 1.0);
    }
    let texel = textureSample(material_texture, material_sampler, surface_uv(in.uv));
    // The GPU season blend overrides the tree bark colour and snow per frame;
    // props, rocks, cards and the grid keep their own materials.
    let season_tree = season_active() && material.detail.z > 0.5;
    var surface_colour = material.color.rgb;
    if (season_tree) {
        surface_colour = season_bark_colour();
    }
    var raw = graph_layer(
        surface_colour * texel.rgb * in.color,
        in.uv,
        clamp(in.height * 0.25, 0.0, 1.0),
        in.normal,
    );
    // Natural bark: plates and furrows, colour mottling, pale lichen flecks and
    // a little moss creeping up from the foot. Ground rocks share this path
    // with their own colour, so the same noise reads as stone.
    let detail = material.detail.x;
    let stone = material.detail.y;
    let around = in.uv.x * 6.28318;
    var ridge = 0.5;
    var knot = 0.0;
    var moss = 0.0;
    var relief = 0.5;
    var crevice = 0.0;
    let bark_depth = material.surface.x;
    let bark_kind = material.surface.y;
    if (stone > 0.0) {
        // Ground rocks: mottled stone plates with a fine grain, so a boulder
        // reads as stone and not as bark.
        let mottle = surface_fbm(in.world * 3.1 + vec3<f32>(1.3, 4.7, 2.1));
        let grain = surface_noise(in.world * 11.0);
        ridge = smoothstep(0.30, 0.70, mottle * 0.72 + grain * 0.28);
        raw = raw * mix(vec3<f32>(0.70, 0.70, 0.72), vec3<f32>(1.08, 1.06, 1.02), ridge);
    } else if (detail > 0.0) {
        let bark = bark_at(in.uv, in.height, bark_kind, bark_depth);
        ridge = bark.ridge;
        knot = bark.knot;
        moss = bark.moss;
        relief = bark.relief;
        crevice = bark.crack;
        raw = raw * bark.gain;
        // Moss is its own matte green cloth over the bark, not a green tint of
        // the furrows: it keeps the plate relief but loses the warm sheen.
        raw = mix(raw, raw * vec3<f32>(0.44, 0.66, 0.28) + vec3<f32>(0.006, 0.018, 0.0), moss * 0.72);
    }
    var snow_amount = material.maps.z;
    if (season_tree) {
        snow_amount = season_snow();
    }
    let base = snow_layer(raw, in.normal, front, snow_amount, in.world, in.shade);
    if (mode > 0.5 && mode < 1.5) {
        if (!visible) { discard; }
        return vec4<f32>(encode(base), 1.0);
    }
    // Soft daylight: direct sun and sky fill, reduced under the canopy by the
    // baked shade so the crown shadows the trunk and lower limbs. Sun colour
    // and strength, ambient fill, ground bounce and the grade all come from
    // the look uniform.
    let gloss = material.params.w;
    let light = normalize(camera.light_dir.xyz);
    var n = normalize(in.normal);
    if (!front) {
        n = -n;
    }
    if (stone > 0.0) {
        let tangent = vec3<f32>(-sin(around), 0.0, cos(around));
        n = normalize(n + tangent * (ridge - 0.5) * (0.55 + material.maps.x * 0.9));
    } else if (detail > 0.0) {
        // Real bark relief: finite differences of the plate height along the
        // around tangent and up the trunk, so crevices sink, plate edges catch
        // the sun and knot collars stand proud. The depth control scales it.
        let du = 0.004;
        let dh = 0.035;
        let relief_u = bark_at(in.uv + vec2<f32>(du, 0.0), in.height, bark_kind, bark_depth).relief;
        let relief_h = bark_at(in.uv, in.height + dh, bark_kind, bark_depth).relief;
        let tangent = vec3<f32>(-sin(around), 0.0, cos(around));
        let slope_u = (relief_u - relief) * (4.0 + 12.0 * bark_depth);
        let slope_h = (relief_h - relief) * (2.6 + 8.0 * bark_depth);
        n = normalize(n + tangent * slope_u + vec3<f32>(0.0, 1.0, 0.0) * slope_h);
    }
    let shade_factor = clamp(in.shade, 0.0, 1.0);
    let soft = camera.sun.w;
    let wrap = clamp((dot(n, light) + soft * 0.30) / (1.0 + soft * 0.30), 0.0, 1.0);
    // Sun shadows: leaf shadows and the plant's own contact shadow fall on
    // the bark; the moss cap stays matte.
    let shadow = sun_shadow(in.world, n, 0.04);
    let diffuse = wrap * camera.light_dir.w * shadow;
    let sky = 0.55 + 0.35 * clamp(n.y, -1.0, 1.0);
    let bounce = max(-n.y, 0.0);
    let sun_gain = select(0.95, 0.94, detail > 0.0);
    var lit = base
        * (
            camera.sun.rgb * diffuse * sun_gain * mix(0.38, 1.0, shade_factor)
                + camera.ambient.rgb * sky * 0.52 * mix(0.64, 1.0, shade_factor)
                + camera.bounce.rgb * bounce * 0.46 * mix(0.54, 1.0, shade_factor)
        )
        * (1.0 + gloss * select(0.25, 0.12, detail > 0.0));
    // Roughness varies across the bark: the furrows are matte and the plates a
    // little smoother, so the sun leaves a soft broken sheen.
    if (stone > 0.0) {
        lit = lit * mix(0.88, 1.08, ridge);
    }
    if (detail > 0.0) {
        // Plates catch the light and the deep crevices stay dark; the cavity
        // term keeps the bark's colour in direct sun instead of washing pale.
        lit = lit * mix(0.86, 1.14, ridge) * mix(0.68, 1.06, clamp(relief, 0.0, 1.0))
            * (1.0 - 0.24 * bark_depth * crevice) * (1.0 - 0.16 * moss);
        let rough = clamp(0.66 + 0.24 * (1.0 - ridge) - gloss * 0.26 + 0.24 * moss, 0.10, 0.97);
        let half_dir = normalize(light + vec3<f32>(0.0, 0.25, 0.55));
        let spec = pow(max(dot(n, half_dir), 0.0), 12.0)
            * (1.0 - rough)
            * 0.32
            * ridge
            * camera.light_dir.w
            * shadow
            * mix(0.3, 1.0, shade_factor)
            * (1.0 - 0.85 * moss);
        lit = lit + camera.sun.rgb * spec;
        // Soft highlight ceiling for bark: a hot sun keeps rich brown plates
        // with dark cracks instead of clipping to a pale sheet.
        let ceiling = vec3<f32>(0.72, 0.62, 0.48);
        lit = lit - max(lit - ceiling, vec3<f32>(0.0)) * (0.22 + 0.28 * bark_depth);
    }
    // Bark bump adds a ridge pattern that catches the light.
    let bump = material.maps.x;
    let ridge_pattern = 0.5 + 0.5 * sin(in.uv.y * 42.0 + in.height * 6.0) * sin(in.uv.x * 18.0);
    lit = lit * (1.0 + bump * 0.45 * (ridge_pattern - 0.5));
    // Bark wetness darkens the bark and adds a cool sheen on the ridges.
    let wet = material.maps.y;
    lit = lit * (1.0 - wet * 0.22) + vec3<f32>(0.07, 0.09, 0.11) * wet * (0.35 + 0.65 * ridge_pattern);
    // The Height slot lifts the upper bark a little, so it reaches the image.
    let lift = clamp(in.height * 0.25, 0.0, 1.0) * material.extra.y * 0.12;
    lit = lit * (1.0 + lift);
    // A node shader graph shapes the sheen from its roughness value.
    if (material.shader_a.x > 0.5) {
        lit = lit * (1.0 + (1.0 - material.shader_b.x) * 0.25);
    }
    if (!visible) { discard; }
    return vec4<f32>(finish(lit, in.world), 1.0);
}

// Map a leaf UV into the 2x2 leaf atlas. Baked card UVs already sit inside
// their own cell, so tiling stays inside that cell.
fn leaf_surface_uv(uv: vec2<f32>) -> vec2<f32> {
    let tiling = material.params.x;
    if (material.uv_rect.z > 0.0 && material.uv_rect.w > 0.0) {
        return material.uv_rect.xy + fract(uv * tiling) * material.uv_rect.zw;
    }
    let cell_float = material.params.y;
    if (cell_float < -1.5) {
        // A baked billboard image: the whole image is one picture.
        return fract(uv * tiling);
    }
    let baked = uv * 2.0;
    let local = baked - floor(baked);
    if (cell_float >= 0.0) {
        // A picked cell overrides every card's baked cell.
        let cell = floor(cell_float + 0.5);
        let origin = vec2<f32>(cell % 2.0, min(floor(cell / 2.0), 1.0));
        return (origin + fract(local * tiling)) * 0.5;
    }
    let origin = floor(baked);
    return (origin + fract(local * tiling)) * 0.5;
}

// Bend the surface normal by a tangent-space normal map sample. The tangent
// frame comes from screen-space derivatives, so the mesh needs no tangents.
fn perturbed_normal(
    normal_in: vec3<f32>,
    world: vec3<f32>,
    uv: vec2<f32>,
    map: vec3<f32>,
    strength: f32,
) -> vec3<f32> {
    let n = normalize(normal_in);
    if (strength <= 0.0) {
        return n;
    }
    let dp1 = dpdx(world);
    let dp2 = dpdy(world);
    let duv1 = dpdx(uv);
    let duv2 = dpdy(uv);
    let det = duv1.x * duv2.y - duv2.x * duv1.y;
    if (abs(det) < 1e-8) {
        return n;
    }
    let tangent = dp1 * duv2.y - dp2 * duv1.y;
    let bitangent = dp2 * duv1.x - dp1 * duv2.x;
    let tlen = length(tangent);
    let blen = length(bitangent);
    if (tlen < 1e-8 || blen < 1e-8) {
        return n;
    }
    let t = tangent / tlen;
    let b = bitangent / blen;
    let sampled = vec3<f32>(map.x * 2.0 - 1.0, map.y * 2.0 - 1.0, map.z * 2.0 - 1.0);
    let scaled = normalize(vec3<f32>(sampled.xy * strength, max(sampled.z, 0.05)));
    return normalize(n + t * scaled.x + b * scaled.y);
}

// Procedural leaf veins: a midrib down the middle and secondary veins that
// leave it and sweep toward the tip along the blade outline, plus a fine
// tertiary net. Returns the proxy height (0..1) of the vein relief in leaf
// local UV space (x across the blade, y base to tip).
fn leaf_vein_height(luv: vec2<f32>) -> f32 {
    let sx = luv.x * 2.0 - 1.0;
    let ax = abs(sx);
    let t = clamp(luv.y, 0.0, 1.0);
    // The blade half-width follows the leaf outline: narrow at the base,
    // widest around the middle, tapering to the tip.
    let span = max(sin(3.14159265 * clamp(t * 0.96 + 0.02, 0.0, 1.0)), 0.0);
    let half_w = 0.70 * pow(span, 0.62) + 0.05;
    let ratio = clamp(ax / half_w, 0.0, 1.0);
    let rib_w = 0.060 * (1.0 - 0.55 * t) + 0.010;
    let rib = 1.0 - smoothstep(rib_w * 0.35, rib_w, ax);
    // Secondary veins sweep toward the tip by 0.22 of a spacing at the margin.
    let phase = (t - 0.22 * ratio) * 7.0 + 0.45;
    let d = abs(phase - round(phase));
    let sec = (1.0 - smoothstep(0.030, 0.150, d))
        * smoothstep(0.03, 0.14, ratio)
        * (1.0 - smoothstep(0.88, 1.0, ratio));
    // Fine tertiary veins between the secondaries.
    let tphase = (t + 0.55 * ratio) * 17.0;
    let td = abs(tphase - round(tphase));
    let tert = (1.0 - smoothstep(0.030, 0.12, td))
        * smoothstep(0.08, 0.30, ratio) * (1.0 - smoothstep(0.85, 1.0, ratio));
    return clamp(max(rib, max(sec * 0.78, tert * 0.34)), 0.0, 1.0);
}

@fragment
fn leaf_fs(in: MeshOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    // The discard waits until the shading is done: an early discard removes
    // lanes from the quad, which changes texture mip selection and normal-map
    // derivatives on the kept lanes and would make a faded pixel differ from
    // the same pixel drawn whole. Shading first keeps every kept pixel
    // identical to the hard-switch frame.
    // The leaf drop of the GPU season blend is deferred to the returns with
    // the LOD dissolve: dropping early would change the texture derivatives
    // of the kept lanes of the same quad.
    let visible = lod_visible(in.fade, in.clip_position.xy)
        && (material.detail.z < 0.5 || season_visible(in.clip_position.xy));
    let mode = material.params.z;
    if (mode > 1.5 && mode < 2.5) {
        if (!visible) { discard; }
        return vec4<f32>(normalize(in.normal) * 0.5 + vec3<f32>(0.5), 1.0);
    }
    let uv = leaf_surface_uv(in.uv);
    let texel = textureSample(material_texture, material_sampler, uv);
    // A back face shows the Back material when it has its own colour. The GPU
    // season blend overrides the tree leaf colour per frame.
    var leaf_colour = material.color.rgb;
    if (material.detail.z > 0.5 && season_active()) {
        leaf_colour = season_leaf_colour();
    }
    // A bloom petal carries a negative canopy shade (see GpuVertex::shade): its
    // vertex tint is then
    // the petal's own colour, already divided by the leaf colour, so a bloom
    // reads as warm red-orange with a yellow throat and keeps its colour in
    // exports. The leaf picture only adds a gentle vein tonal shift.
    let petal = in.shade < -0.5;
    var base = leaf_colour * texel.rgb * in.color;
    if (!front && material.back.w > 0.5) {
        base = material.back.rgb * texel.rgb * in.color;
    }
    // The back of a leaf is a matte, slightly cooler green, never a flat pale
    // or white card, so a folded leaf still reads as a leaf from behind. It is
    // a little darker than the front but never dark enough to read black.
    if (petal) {
        let vein = dot(texel.rgb, vec3<f32>(0.299, 0.587, 0.114));
        base = leaf_colour * in.color * 0.80 * (0.72 + 0.55 * vein);
        // Petals are lit from the front and the back: the back stays bright
        // and only slightly warmer, never the dark leaf underside.
        if (!front) {
            base = base * vec3<f32>(0.94, 0.90, 0.84);
        }
    } else {
        if (!front) {
            base = base * vec3<f32>(0.88, 0.94, 0.86);
        }
        // Leaf albedo gain: the leaf pictures are painted dark, so a gain lifts
        // every leaf to a fresh readable green.
        base = base * 1.55 + vec3<f32>(0.005, 0.010, 0.003);
        // Young leaves at the crown tips are lighter and a touch yellower than
        // the older, deeper leaves low on the plant.
        let age = smoothstep(0.70, 1.0, clamp(in.shade, 0.0, 1.0));
        base = mix(base, base * vec3<f32>(1.10, 1.08, 0.84) + vec3<f32>(0.008, 0.011, 0.002), age * 0.32);
    }
    // Alpha Cutout keeps only the solid part of the card; Lit keeps the soft
    // edge, so the two modes give different pixels.
    // The threshold comes from the Opacity map slot and the leaf mask. The
    // lighter soft edge is a third of it, so the default 0.6 gives 0.2 and 0.6.
    let cut = select(material.params.w * 0.3333, material.params.w, mode > 2.5);
    if (texel.a < cut) {
        discard;
    }
    // Per-species hue variance: each leaf gets a small hue shift from its own
    // seeded tint, so a crown carries warm and cool greens from one species
    // colour and one palette control.
    let hue_amt = material.surface.y;
    if (hue_amt > 0.001 && !petal) {
        let leaf_id = dot(in.color, vec3<f32>(12.9898, 78.233, 37.719));
        let h = fract(sin(leaf_id) * 43758.5453);
        let shift = (h * 2.0 - 1.0) * hue_amt * 0.55;
        base = vec3<f32>(
            base.r * (1.0 + shift * 1.15),
            base.g * (1.0 - shift * 0.38),
            base.b * (1.0 - shift * 0.55),
        );
    }
    // Procedural leaf anatomy: midrib, secondary veins that follow the outline
    // and a fine tertiary net, shaped in leaf local UV space. Vein depth sets
    // the tone contrast, the dark crease beside each vein and the relief tilt
    // of the normal. Only real tree leaves get veins, not cards or grass.
    let vein_depth = material.surface.x;
    let veins_on = vein_depth > 0.001 && !petal && material.detail.z > 0.5;
    let luv = fract(in.uv * 2.0);
    var vein_grad = vec2<f32>(0.0, 0.0);
    if (veins_on) {
        let h0 = leaf_vein_height(luv);
        let hu = leaf_vein_height(luv + vec2<f32>(0.003, 0.0));
        let hv = leaf_vein_height(luv + vec2<f32>(0.0, 0.003));
        vein_grad = vec2<f32>(hu - h0, hv - h0) / 0.003;
        let vein_tone = mix(base, base * vec3<f32>(1.34, 1.40, 1.18) + vec3<f32>(0.010, 0.024, 0.004), h0 * 0.62);
        // A dark crease beside each vein makes the pale rib read raised.
        let crease = clamp(length(vein_grad) * 0.035, 0.0, 0.5) * (1.0 - h0);
        base = vein_tone * (1.0 - vein_depth * crease * 0.55);
    }
    // A leaf node shader graph modulates the leaf colour live.
    let raw = graph_layer(
        base,
        in.uv,
        clamp(in.height * 0.20, 0.0, 1.0),
        in.normal,
    );
    // The Two-sided tick: off, the back of a card is shaded as a back face.
    let face = front || material.extra.z > 0.5;
    var leaf_snow = material.maps.z;
    if (material.detail.z > 0.5 && season_active()) {
        leaf_snow = season_snow();
    }
    base = snow_layer(raw, in.normal, face, leaf_snow, in.world, in.shade);
    if (mode > 0.5 && mode < 1.5) {
        if (!visible) { discard; }
        return vec4<f32>(encode(base), 1.0);
    }
    // A baked billboard card already holds its light, so it keeps the texel.
    if (material.extra.w > 0.5) {
        if (!visible) { discard; }
        return vec4<f32>(finish(base, in.world), 1.0);
    }
    // The leaf normal and roughness maps shape the Lit leaf. Without a map
    // the vertex normal and a smooth leaf are used, which keeps the common
    // case (no maps) free of the extra samples.
    var lit_normal = in.normal;
    if (material.maps.x > 0.0) {
        let normal_sample = textureSample(normal_map, material_sampler, uv).rgb;
        lit_normal = perturbed_normal(in.normal, in.world, uv, normal_sample, material.maps.x);
    }
    if (veins_on) {
        // Vein relief: tilt the shading normal along the vein height gradient,
        // using the leaf's own tangent frame from mesh derivatives.
        let dp1 = dpdx(in.world);
        let dp2 = dpdy(in.world);
        let duv1 = dpdx(in.uv);
        let duv2 = dpdy(in.uv);
        let det = duv1.x * duv2.y - duv2.x * duv1.y;
        if (abs(det) > 1e-8) {
            let tangent_lat = normalize(dp1 * duv2.y - dp2 * duv1.y);
            let tangent_long = normalize(dp2 * duv1.x - dp1 * duv2.x);
            let gx = clamp(vein_grad.x, -40.0, 40.0);
            let gy = clamp(vein_grad.y, -40.0, 40.0);
            let relief = vein_depth * 0.014;
            lit_normal = normalize(lit_normal - tangent_lat * gx * relief - tangent_long * gy * relief);
        }
    }
    var rough = 0.0;
    if (material.maps.y > 0.0) {
        rough = textureSample(roughness_map, material_sampler, uv).r;
    }
    let light = normalize(camera.light_dir.xyz);
    let light_on = camera.light_dir.w;
    var n = normalize(lit_normal);
    // A back face is lit by its own normal (the underside faces the viewer
    // and the sky), not by the front normal pointing away.
    if (!front) {
        n = -n;
    }
    // Soft self-shadowing baked per leaf: inner and lower leaves sit in the
    // shade of the leaves above them, and the crown edge catches the sun.
    // A bloom petal sits in the open at the shoot tip, so it keeps full light.
    let canopy = select(clamp(in.shade, 0.0, 1.0), 1.0, petal);
    // Sun shadows from the shadow map: leaf shadows fall across other leaves
    // and the trunk, and the canopy floor stays in deep shade.
    let shadow = sun_shadow(in.world, n, 0.05);
    // Wrap lighting: a leaf keeps colour a little past the terminator, so the
    // crown reads soft instead of faceted.
    let ndl = dot(n, light);
    let sun_soft = camera.sun.w;
    let wrap = clamp((ndl + 0.42 + sun_soft * 0.25) / (1.42 + sun_soft * 0.25), 0.0, 1.0);
    let soft = wrap * wrap * (3.0 - 2.0 * wrap);
    let sun = soft * light_on * mix(0.36, 1.0, canopy) * 1.24 * shadow;
    let sky = 0.62 + 0.30 * clamp(n.y, -1.0, 1.0);
    let ambient = sky * 1.02 * mix(0.62, 1.0, canopy);
    // Cool light from the sky above and a warm bounce from below.
    let fill = camera.ambient.rgb * ambient
        + camera.bounce.rgb * max(-n.y, 0.0) * 0.22 * mix(0.55, 1.0, canopy);
    let sunlight = camera.sun.rgb;
    var lit = base * (fill + sunlight * sun);
    // Subsurface scatter and translucency: soft light keeps the shaded side of
    // a leaf green instead of black, and thin back-lit leaves glow warm.
    let through = material.maps.w;
    let subsurface = material.extra.x;
    let back_light = max(-ndl, 0.0);
    // Sky light and sun light both feed the translucency: a leaf glows only
    // from the light that reaches it, so at night or in deep shade it stays
    // deep instead of neon.
    let sky_light = camera.ambient.rgb * (0.55 + 0.45 * clamp(n.y, -1.0, 1.0)) * mix(0.62, 1.0, canopy)
        + camera.bounce.rgb * max(-n.y, 0.0) * 0.18 * mix(0.55, 1.0, canopy);
    let sun_light = sunlight * light_on * mix(0.36, 1.0, canopy) * shadow;
    let glow = through * (0.18 + 0.64 * back_light) + subsurface * (0.14 + 0.26 * max(ndl, 0.0));
    let warmth = vec3<f32>(1.0 + through * 0.30, 1.0 + through * 0.34, 1.0 - through * 0.20);
    // An underside seen from the back is lit by the light that passes through
    // the blade, so a back-lit leaf stays a deep green instead of going black;
    // it is still matte and darker than the sunlit front. A leaf in shadow
    // still glows a little with the light scattered through the crown.
    let through_gain = select(1.7, 1.0, front);
    let transmitted = base * glow * warmth * through_gain
        * (sun_light * soft * 0.62 + sky_light * 0.52);
    lit = lit + transmitted;
    let glow_shadow = mix(0.45, 1.0, shadow);
    // Rim light: the thin edge of a leaf catches the sun where the view runs
    // along the blade, strongest on back-lit, translucent leaves.
    let view = normalize(camera.camera_pos.xyz - in.world);
    let rim = pow(1.0 - clamp(abs(dot(n, view)), 0.0, 1.0), 3.0);
    let rim_light = rim * (0.10 + 0.44 * back_light) * light_on * mix(0.35, 1.0, canopy)
        * select(0.55, 1.0, front);
    lit = lit + sunlight * rim_light * (0.34 + through * 0.62) * (0.35 + base * 0.65) * mix(0.4, 1.0, shadow);
    // A lighter edge rim along the blade margin: the picture's alpha fades at
    // the margin, so a neighbour sample finds the edge and lifts it toward a
    // fresh yellow-green that catches the light from either side.
    let edge = 1.0 - min(
        min(textureSample(material_texture, material_sampler, uv + vec2<f32>(0.016, 0.0)).a,
            textureSample(material_texture, material_sampler, uv - vec2<f32>(0.016, 0.0)).a),
        min(textureSample(material_texture, material_sampler, uv + vec2<f32>(0.0, 0.016)).a,
            textureSample(material_texture, material_sampler, uv - vec2<f32>(0.0, 0.016)).a),
    );
    let edge_tone = base * 1.40 + vec3<f32>(0.015, 0.045, 0.010);
    // Edge thinning: the margin is thinner than the blade, so more light
    // passes through it. The rim glow is tied to the sun and sky light and
    // grows with translucency, while the margin colour thins to a lighter,
    // fresher green.
    let thin = clamp(edge * (0.35 + 0.65 * through), 0.0, 1.0);
    let edge_sun = sunlight * (0.25 + 0.75 * soft) * light_on * mix(0.35, 1.0, canopy) * shadow;
    let edge_sky = camera.ambient.rgb * (0.45 + 0.45 * sky) * mix(0.60, 1.0, canopy);
    let edge_lit = edge_sun * (0.30 + 0.55 * through) * clamp(0.5 + 0.5 * ndl, 0.0, 1.0)
        + edge_sky * (0.34 + 0.42 * (through + subsurface * 0.5));
    lit = lit + edge_tone * thin * edge_lit * 0.95;
    lit = lit * (1.0 + edge * through * 0.10);
    // No leaf goes black: the sky fill alone keeps every leaf a readable
    // green, so the shaded crown depth stays coloured. Petals keep a warm
    // sky fill on both faces so no bloom is dark or clipped.
    let sky_floor = camera.ambient.rgb * 0.80 + vec3<f32>(0.10, 0.12, 0.09);
    lit = max(lit, base * sky_floor * select(0.85, 1.0, petal));
    // A soft waxy sheen on leaves that face the sun.
    let graph_rough = select(material.maps.y, material.maps.y * (1.0 - material.shader_b.x) * 1.25, material.shader_a.x > 0.5);
    let gloss = min((1.0 - rough) * graph_rough, 1.0);
    // Specular fades with the albedo: a dark leaf keeps its green under a
    // highlight instead of washing out pale, and small glints stay small.
    let albedo = clamp(dot(base, vec3<f32>(0.2126, 0.7152, 0.0722)) * 9.0, 0.08, 1.0);
    // Back faces stay matte: a small share of the sheen and the gleam.
    let matte = select(0.15, 1.0, front);
    let sheen = pow(clamp(ndl * 0.5 + 0.5, 0.0, 1.0), 5.0) * gloss * 0.16 * albedo * light_on * canopy * matte * shadow;
    lit = lit + sunlight * sheen;
    // A view-dependent glossy highlight: waxy leaves catch a bright gleam
    // where the half vector lines up with the tilted, bump-mapped normal.
    let half_dir = normalize(light + view);
    let shininess = mix(56.0, 7.0, clamp(rough, 0.0, 1.0));
    let gleam = pow(max(dot(n, half_dir), 0.0), shininess) * gloss * 0.30 * albedo
        * light_on * mix(0.30, 1.0, canopy) * matte * shadow;
    lit = lit + sunlight * gleam;
    // Leaf-to-stem ambient occlusion: the blade root sits in the shade of the
    // petiole and the leaves above it, so the first part of every blade is
    // darker than its tip. UV y runs 0 at the stem end to 1 at the tip.
    let blade_y = fract(in.uv.y);
    let base_ao = select(0.50 + 0.50 * smoothstep(0.0, 0.26, blade_y), 1.0, petal);
    lit = lit * base_ao;
    // The Height slot lifts the upper leaves a little.
    lit = lit * (1.0 + clamp(in.height * 0.25, 0.0, 1.0) * material.extra.y * 0.08);
    if (!visible) { discard; }
    return vec4<f32>(finish(lit, in.world), 1.0);
}

@fragment
fn line_fs() -> @location(0) vec4<f32> {
    return vec4<f32>(material.color.rgb, 1.0);
}

struct GridIn {
    @location(0) position: vec3<f32>,
    @location(1) color: vec4<f32>,
};

struct GridOut {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) color: vec4<f32>,
};

@vertex
fn grid_vs(in: GridIn) -> GridOut {
    var out: GridOut;
    out.clip_position = camera.view_proj * vec4<f32>(in.position, 1.0);
    out.color = in.color;
    return out;
}

@fragment
fn grid_fs(in: GridOut) -> @location(0) vec4<f32> {
    return in.color;
}

struct GroundOut {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) world: vec3<f32>,
};

@vertex
fn ground_vs(in: GridIn) -> GroundOut {
    var out: GroundOut;
    out.clip_position = camera.view_proj * vec4<f32>(in.position, 1.0);
    out.world = in.position;
    return out;
}

// One curled fallen leaf in a cell of the litter layer: rgb is its colour and
// a is its coverage. Cells hold at most one flake, so the litter reads as
// separate leaves on the soil instead of one brown stain.
fn leaf_flakes(p: vec2<f32>, scale: f32, seed: f32) -> vec4<f32> {
    let q = p / scale + vec2<f32>(seed, seed * 1.7);
    let cell = floor(q);
    let f = fract(q) - 0.5;
    let h = surface_hash(vec3<f32>(cell.x, cell.y, seed));
    if (h < 0.42) {
        return vec4<f32>(0.0);
    }
    let h2 = surface_hash(vec3<f32>(cell.y, cell.x, seed + 3.1));
    let ang = h * 6.2831853;
    let c = cos(ang);
    let s = sin(ang);
    let r = vec2<f32>(f.x * c - f.y * s, f.x * s + f.y * c);
    let half_len = 0.20 + 0.20 * h2;
    let half_wid = 0.07 + 0.09 * h2;
    let d = length(r / vec2<f32>(half_len, half_wid));
    let inside = 1.0 - smoothstep(0.80, 1.0, d);
    if (inside <= 0.0) {
        return vec4<f32>(0.0);
    }
    // A paler midrib down the leaf, a darker curled rim and a dry to rusty tone.
    let rib = 1.0 - smoothstep(0.0, 0.16, abs(r.y));
    let hue = surface_hash(vec3<f32>(cell.x + 7.0, cell.y + 1.0, seed + 9.7));
    var colour = mix(vec3<f32>(0.155, 0.062, 0.022), vec3<f32>(0.290, 0.150, 0.045), h2);
    colour = mix(colour, vec3<f32>(0.095, 0.070, 0.032), smoothstep(0.55, 0.95, hue) * 0.7);
    colour = colour * (0.72 + 0.45 * rib) * (0.85 + 0.30 * (0.5 - r.x));
    return vec4<f32>(colour, inside);
}

// One small stone in a cell: rgb is its colour, a its coverage. A sparse set
// of cells holds a rounded pebble with a lit dome and a dark contact edge.
fn small_stones(p: vec2<f32>, scale: f32, seed: f32) -> vec4<f32> {
    let q = p / scale + vec2<f32>(seed, seed * 0.7);
    let cell = floor(q);
    let f = fract(q) - 0.5;
    let h = surface_hash(vec3<f32>(cell.x, cell.y, seed));
    if (h < 0.86) {
        return vec4<f32>(0.0);
    }
    let h2 = surface_hash(vec3<f32>(cell.y + 1.3, cell.x + 4.7, seed));
    let h3 = surface_hash(vec3<f32>(cell.x + 8.1, cell.y + 2.9, seed + 5.0));
    let off = (vec2<f32>(h2, h3) - 0.5) * 0.36;
    let d = length((f - off) / vec2<f32>(0.20, 0.14));
    let inside = 1.0 - smoothstep(0.72, 1.0, d);
    if (inside <= 0.0) {
        return vec4<f32>(0.0);
    }
    let dome = sqrt(max(1.0 - d * d, 0.0));
    let base = mix(vec3<f32>(0.060, 0.056, 0.050), vec3<f32>(0.140, 0.122, 0.094), h2);
    let speck = 0.82 + 0.36 * surface_noise(vec3<f32>(f.x * 21.0 + cell.x, seed, f.y * 21.0 + cell.y));
    // The dome catches the light and the rim falls into the soil shadow.
    let rim = smoothstep(1.0, 0.55, d);
    return vec4<f32>(base * speck * (0.62 + 0.55 * dome) * (0.55 + 0.45 * rim), inside);
}

// Forest floor: dark loam with broad damp and dry patches, fine soil grain,
// small rounded stones, curled leaf litter and velvet moss patches, lit by the
// scene sun and sky and dropped into the shade of every plant.
@fragment
fn ground_fs(in: GroundOut) -> @location(0) vec4<f32> {
    let p = in.world.xz;
    let broad = surface_fbm(vec3<f32>(p.x * 0.22, 3.7, p.y * 0.22));
    let mid = surface_fbm(vec3<f32>(p.x * 0.85, 9.1, p.y * 0.85));
    // Soft clods 20 to 40 cm across, never a pale speckle.
    let clod = surface_fbm(vec3<f32>(p.x * 3.1, 11.0, p.y * 3.1));
    var albedo = mix(
        vec3<f32>(0.062, 0.040, 0.022),
        vec3<f32>(0.132, 0.090, 0.050),
        smoothstep(0.32, 0.72, broad),
    );
    albedo = mix(albedo, vec3<f32>(0.046, 0.028, 0.016), smoothstep(0.55, 0.80, mid) * 0.55);
    // Velvet moss patches with a fine cushion grain.
    let moss_field = surface_fbm(vec3<f32>(p.x * 0.50 + 11.0, 6.1, p.y * 0.50 + 3.0));
    let moss = smoothstep(0.54, 0.72, moss_field);
    let cushion = 0.72 + 0.55 * surface_fbm(vec3<f32>(p.x * 9.0, 21.0, p.y * 9.0));
    albedo = mix(albedo, vec3<f32>(0.026, 0.068, 0.014) * cushion, moss * 0.82);
    // Loam clods turn damp hollows into dry crumbs.
    albedo = albedo * mix(0.84, 1.15, clod);
    // Fine grain at a centimetre scale: a soft warm and cool texture.
    let grain = surface_noise(vec3<f32>(p.x * 24.0, 15.0, p.y * 24.0)) - 0.5;
    albedo = albedo * (1.0 + grain * 0.26);
    // Curled leaf litter: many small flakes, denser away from the moss.
    let litter_mask = clamp(1.0 - moss * 0.70, 0.0, 1.0) * smoothstep(0.22, 0.50, surface_fbm(vec3<f32>(p.x * 0.9 + 5.0, 2.3, p.y * 0.9 + 1.0)));
    let litter_small = leaf_flakes(p, 0.13, 2.0);
    let litter_big = leaf_flakes(p, 0.23, 7.0);
    albedo = mix(albedo, litter_small.rgb * 0.72, litter_small.a * 0.80 * litter_mask);
    albedo = mix(albedo, litter_big.rgb * 0.72, litter_big.a * 0.80 * litter_mask);
    // Small stones: a fine layer of gravel pebbles and a few larger ones.
    let grit_stone = small_stones(p, 0.22, 3.0);
    let big_stone = small_stones(p + vec2<f32>(13.0, 7.0), 0.58, 11.0);
    albedo = mix(albedo, grit_stone.rgb, grit_stone.a * 0.80);
    albedo = mix(albedo, big_stone.rgb, big_stone.a * 0.72);
    let bump = surface_fbm(vec3<f32>(p.x * 2.2, 41.0, p.y * 2.2)) - 0.5;
    let grit = surface_noise(vec3<f32>(p.x * 17.0, 31.0, p.y * 17.0)) - 0.5;
    let n = normalize(vec3<f32>(bump * 0.65 + grit * 0.40, 1.0, bump * 0.48 + grit * 0.28));
    // Sun shadows on the floor: the canopy throws dappled patches and every
    // plant gets its soft contact shadow.
    let ground_shadow = sun_shadow(in.world, vec3<f32>(0.0, 1.0, 0.0), 0.02);
    let lit = shade(albedo, n, true) * mix(1.0, ground_shadow, 0.86);
    // The ground darkens with distance first, so the far floor reads as
    // shaded earth instead of a bright flat sheet, then the shared height fog
    // in finish() veils it with the same optical depth as every other surface.
    let d = length(in.world - camera.camera_pos.xyz);
    let darken = 1.0 - 0.52 * smoothstep(4.0, 70.0, d);
    return vec4<f32>(finish(lit * darken, in.world), 1.0);
}

struct AoParams {
    texel: vec2<f32>,
    radius: f32,
    strength: f32,
};

@group(0) @binding(0) var depth_texture: texture_depth_2d;
@group(0) @binding(1) var<uniform> ao: AoParams;

@vertex
fn ao_vs(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    var positions = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>(3.0, -1.0),
        vec2<f32>(-1.0, 3.0),
    );
    let corner = positions[index];
    return vec4<f32>(corner, 0.0, 1.0);
}

// Depth only: a pixel is darker when the pixels around it sit in front of it.
@fragment
fn ao_fs(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let dims = vec2<i32>(textureDimensions(depth_texture));
    let limit = max(dims - vec2<i32>(1), vec2<i32>(0));
    let pixel = clamp(vec2<i32>(at.xy), vec2<i32>(0), limit);
    let center = textureLoad(depth_texture, pixel, 0);
    // The sky sits at 1.0, so nothing blocks it.
    if (center >= 1.0) {
        return vec4<f32>(1.0, 1.0, 1.0, 1.0);
    }
    var blocked = 0.0;
    var samples = 0.0;
    for (var ring = 1; ring <= 2; ring = ring + 1) {
        let reach = f32(ring) * ao.radius;
        for (var i = 0; i < 8; i = i + 1) {
            let angle = f32(i) * 0.7853982;
            let offset = vec2<i32>(vec2<f32>(cos(angle), sin(angle)) * reach);
            let spot = clamp(pixel + offset, vec2<i32>(0), limit);
            let other = textureLoad(depth_texture, spot, 0);
            samples = samples + 1.0;
            if (other < 1.0 && other < center - 0.000002) {
                // A smaller depth means nearer the camera, so it blocks light.
                // The whole scene sits close to 1.0 in depth, so the gap is a
                // count and not a weight.
                blocked = blocked + 1.0;
            }
        }
    }
    let open = clamp(1.0 - (blocked / samples) * ao.strength, 0.35, 1.0);
    return vec4<f32>(open, open, open, 1.0);
}

struct SkyOut {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn sky_vs(@builtin(vertex_index) index: u32) -> SkyOut {
    var positions = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>(3.0, -1.0),
        vec2<f32>(-1.0, 3.0),
    );
    let p = positions[index];
    var out: SkyOut;
    out.clip_position = vec4<f32>(p, 0.0, 1.0);
    out.uv = p * 0.5 + 0.5;
    return out;
}

@fragment
fn sky_fs(in: SkyOut) -> @location(0) vec4<f32> {
    let t = clamp(in.uv.y, 0.0, 1.0);
    let mode = camera.sky_top.w;
    if (mode > 1.5) {
        // Dark viewport: the old cool gradient.
        let bottom = vec3<f32>(0.15, 0.16, 0.17);
        let top = vec3<f32>(0.045, 0.06, 0.08);
        return vec4<f32>(mix(bottom, top, t), 1.0);
    }
    if (mode > 0.5) {
        // Studio neutral: a calm grey sweep lit by the sky brightness.
        let bottom = vec3<f32>(0.42, 0.43, 0.45);
        let top = vec3<f32>(0.25, 0.26, 0.28);
        let c = mix(bottom, top, t) * camera.ambient.w;
        return vec4<f32>(clamp(c, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
    }
    let ndc = vec2<f32>(in.uv.x * 2.0 - 1.0, in.uv.y * 2.0 - 1.0);
    var ray = camera.sky_ray[2].xyz + camera.sky_ray[0].xyz * ndc.x + camera.sky_ray[1].xyz * ndc.y;
    if (length(ray) < 1e-6) {
        ray = vec3<f32>(0.0, ndc.y, -1.0);
    }
    return vec4<f32>(sky_gradient(ray), 1.0);
}

// Volumetric sun shafts: real beams in the air. The full-screen pass marches
// each view ray through the air in world space and sums a sunlit beam field,
// so the beams sit in the air in front of and between the plants, with soft
// edges that fade with distance. No depth texture is read, so the desktop
// viewport and the browser build draw the same beams.
fn beam_field(world: vec3<f32>) -> f32 {
    let sun = normalize(camera.light_dir.xyz);
    var across = cross(sun, vec3<f32>(0.0, 0.0, 1.0));
    let len = length(across);
    if (len < 1e-4) {
        return 0.0;
    }
    across = across / len;
    let along = cross(sun, across);
    let w = max(camera.shaft.z, 0.05);
    // Beams are slabs that run along the light: a band pattern across the sun,
    // a slow wobble along the column that bends each beam, and a slow drift
    // along the sun that breaks one beam into sunlit stretches and shade.
    let v = dot(world, along);
    let s = dot(world, sun);
    let wobble = surface_noise(vec3<f32>(v * 0.07, s * 0.035, 3.0)) * 0.9;
    let u = dot(world, across) / w + wobble;
    let band = 0.5 + 0.5 * sin(u * 6.2831853);
    let core = pow(band, 5.0);
    let stretch = 0.45 + 0.55 * surface_noise(vec3<f32>(v * 0.06 + 1.7, s * 0.05, 9.0));
    return core * stretch * core;
}

@fragment
fn shaft_fs(in: SkyOut) -> @location(0) vec4<f32> {
    let strength = camera.shaft.x * camera.light_dir.w;
    if (strength <= 0.001 || camera.sky_top.w > 0.5) {
        return vec4<f32>(0.0, 0.0, 0.0, 0.0);
    }
    let ndc = vec2<f32>(in.uv.x * 2.0 - 1.0, in.uv.y * 2.0 - 1.0);
    var ray = camera.sky_ray[2].xyz + camera.sky_ray[0].xyz * ndc.x + camera.sky_ray[1].xyz * ndc.y;
    if (length(ray) < 1e-6) {
        return vec4<f32>(0.0, 0.0, 0.0, 0.0);
    }
    let dir = normalize(ray);
    let eye = camera.camera_pos.xyz;
    // The beams end at the ground plane or at the beam length, whichever
    // comes first.
    var reach = max(camera.shaft.y, 1.0);
    if (dir.y < -0.001) {
        reach = min(reach, max(-eye.y / dir.y, 0.0));
    }
    let sun = normalize(camera.light_dir.xyz);
    let toward = max(dot(dir, sun), 0.0);
    let phase = 0.35 + 0.65 * toward * toward;
    // The beams fan out from the sun's place in the sky: a screen ray gets an
    // angle around the sun direction, and the air along it is bright only in
    // the thin wedges where the noise on that angle peaks. The wedges bend and
    // break along the ray, so the beams are separate shafts of warm air with
    // clear dark gaps between them, not one even sheet of haze.
    let across = normalize(cross(sun, vec3<f32>(0.0, 0.0, 1.0)) + vec3<f32>(1e-5));
    let up2 = cross(sun, across);
    let theta = atan2(dot(dir, up2), dot(dir, across));
    // Interleaved gradient noise: a per-pixel start for the march, so the
    // steps never band.
    let px = in.clip_position.xy;
    let dither = fract(52.9829189 * fract(0.06711056 * px.x + 0.00583715 * px.y));
    let steps = 16.0;
    var acc = 0.0;
    for (var i = 0; i < 16; i = i + 1) {
        let f = (f32(i) + dither) / steps;
        // More samples near the lens, where the beams are thickest.
        let t = f * f * reach;
        let world = eye + dir * t;
        let fade = smoothstep(0.10, 1.0, t) * exp(-t * 0.045);
        // Only sunlit air glows: the shadow map cuts each column where a leaf
        // or a trunk stands between that point and the sun, so the beams come
        // out of the canopy gaps and thin where the crown is closed.
        let bend = surface_noise(vec3<f32>(world.x * 0.12, world.z * 0.12, world.y * 0.05));
        let band = 0.5 + 0.5 * sin(theta * 11.0 + bend * 2.4 + dot(world, sun) * 0.05);
        let core = pow(band, 8.0);
        let field = core * 3.2 * sun_ray_open(world);
        acc += field * fade * 2.0 * f;
    }

    // dt = 2 f reach df, so the step sum times reach / steps is the integral.
    let integral = acc * reach / steps;
    let sun_gain = clamp((camera.sun.x + camera.sun.y + camera.sun.z) / 3.0, 0.0, 1.5);
    let amount = clamp(integral * 0.28 * strength * phase, 0.0, 0.40);
    // The beam is the shaft colour with a warm core: the denser the column,
    // the closer the colour lifts toward pale warm sunlit air. The amount is
    // the alpha, so the beam veils what lies behind it instead of adding on
    // top and blowing out the sky.
    let hot = clamp(integral * 0.55 * strength * phase, 0.0, 1.0);
    let warm_core = camera.shaft_colour.rgb * 0.90 + vec3<f32>(0.12, 0.07, 0.02);
    let c = mix(camera.shaft_colour.rgb * 0.94, warm_core * 1.06, hot);
    return vec4<f32>(clamp(c * (0.78 + 0.28 * sun_gain), vec3<f32>(0.0), vec3<f32>(1.0)), amount);
}

// The sky gradient for a world view direction: the ray gives the real
// elevation, so the horizon colour sits at the horizon above the ground line
// and the zenith colour fills the sky above it. A warm glow gathers low in
// the sky, strongest on the sun side, the glow and sun disc follow the sun's
// strength, and the light shaft strength adds a soft sun glow. Returns the
// display colour the sky pass draws, so the ground haze can fade into the
// same colour at the horizon.
fn sky_gradient(dir_in: vec3<f32>) -> vec3<f32> {
    let dir = normalize(dir_in);
    let horizon = camera.sky_horizon.rgb;
    let zenith = camera.sky_top.rgb;
    let up = clamp(dir.y, 0.0, 1.0);
    let sun = normalize(camera.light_dir.xyz);
    let sun_hue = clamp(
        camera.sun.rgb / max(max(camera.sun.x, max(camera.sun.y, camera.sun.z)), 0.001),
        vec3<f32>(0.0),
        vec3<f32>(1.0),
    );
    let dir_h = normalize(vec2<f32>(dir.x, dir.z) + vec2<f32>(1e-5, 0.0));
    let sun_h = normalize(vec2<f32>(sun.x, sun.z) + vec2<f32>(1e-5, 0.0));
    let side = clamp(dot(dir_h, sun_h) * 0.5 + 0.5, 0.0, 1.0);
    let shafts = camera.shaft.x * camera.light_dir.w;
    // The glows follow the sun's strength, so a dim or night sun leaves a
    // dark sky instead of a white haze.
    let sun_power = clamp(max(camera.sun.x, max(camera.sun.y, camera.sun.z)), 0.0, 1.2);
    let low = pow(1.0 - up, 4.0);
    let warm = mix(horizon, sun_hue, 0.45 + 0.35 * side);
    // One smooth rise from the horizon colour to the zenith: no step or band
    // at the horizon, so the sky meets the ground haze without a seam at any
    // camera height. The low warm glow fades smoothly with elevation.
    let rise = 1.0 - exp(-up * 3.0);
    var c = mix(horizon, zenith, pow(rise, 0.62));
    // A soft broad cloud shelf high in the sky breaks the gradient into
    // layers without drawing stripes.
    let layer = surface_noise(vec3<f32>(dir_h.x * 1.1 + 3.0, up * 2.6 + 1.3, dir_h.y * 1.1));
    let shelf = smoothstep(0.50, 0.85, layer) * smoothstep(0.0, 0.34, up) * (1.0 - smoothstep(0.55, 0.95, up));
    c = mix(c, mix(c, horizon, 0.55), shelf * 0.20);
    c = c + warm * low * (0.05 + 0.16 * side * side) * (0.50 + 0.28 * shafts) * sun_power;
    // A soft sun glow, strongest with the light shafts on.
    let toward = max(dot(dir, sun), 0.0);
    c = c + sun_hue * pow(toward, 28.0) * (0.08 + 0.30 * shafts) * sun_power;
    c = c * camera.ambient.w * camera.tone.x;
    return clamp(c, vec3<f32>(0.0), vec3<f32>(1.0));
}

// The multiply pass needs a return of 1 so it leaves the colour untouched.
@fragment
fn ao_off_fs() -> @location(0) vec4<f32> {
    return vec4<f32>(1.0, 1.0, 1.0, 1.0);
}
"#;
