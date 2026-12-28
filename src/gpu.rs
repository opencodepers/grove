//! Headless rendering through the real wgpu viewport pipeline.
//!
//! `SceneRenderer` needs only a wgpu device and queue, not a window or a
//! surface, so this module can create a device, draw the tree into an offscreen
//! texture and copy the pixels back. No software rasterizer is involved.
//!
//! A software Vulkan adapter (Mesa lavapipe) is used when the machine has no
//! GPU. When no adapter exists at all, the functions return an error that says
//! so, and the caller can skip the check.

use crate::mesh::TreeMesh;
use crate::model::Materials;
use crate::renderer::{COLOR_FORMAT, DEPTH_FORMAT, DisplayMode, MaterialSlot, SceneRenderer};

pub use crate::renderer::Backdrop;
use eframe::egui::epaint::mutex::RwLock;
use eframe::egui_wgpu::RenderState;
pub use eframe::wgpu;
use glam::Mat4;
use image::RgbaImage;
use std::sync::Arc;

/// One rendered frame and the adapter that drew it.
#[derive(Debug)]
pub struct GpuFrame {
    pub image: RgbaImage,
    /// Adapter name, backend and device type, ready to print.
    pub adapter: String,
}

impl GpuFrame {
    pub fn adapter_line(&self) -> &str {
        &self.adapter
    }
}

/// True when the error means "this machine has no usable adapter".
pub fn is_no_adapter(error: &str) -> bool {
    error.starts_with("No GPU adapter")
}

/// Draw `tree` offscreen at `size` with the real viewport pipeline.
///
/// The backdrop is the same one the app uses. Use [`Backdrop::Transparent`] to
/// keep the alpha channel for an alpha check.
pub fn render(
    tree: &TreeMesh,
    materials: &Materials,
    view_proj: Mat4,
    size: [u32; 2],
    backdrop: Backdrop,
) -> Result<GpuFrame, String> {
    render_with_backends(tree, materials, view_proj, size, backdrop, backends())
}

/// Draw the same tree in all four seasons with the real viewport pipeline.
///
/// `params` and `materials` are the base plant, before any season. Every
/// scene shares one framing, taken from the largest of the four trees, so the
/// four pictures sit side by side and the winter tree is the same tree with
/// most leaves gone.
pub fn render_seasons(
    params: &crate::model::TreeParams,
    materials: &Materials,
    growth: f32,
    size: [u32; 2],
) -> Result<Vec<(crate::tree::season::Season, RgbaImage)>, String> {
    use crate::tree::season::{Season, seasonal_materials, seasonal_params};
    let mut built = Vec::new();
    for season in Season::ALL {
        let seasonal = seasonal_params(params, season, 1.0);
        let mesh = crate::tree::generator::generate_level(&seasonal, 0, growth);
        let seasonal_materials = seasonal_materials(materials, season, 1.0);
        built.push((season, mesh, seasonal_materials));
    }
    let mut bounds: Option<crate::mesh::Bounds> = None;
    for (_, mesh, _) in &built {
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
    let bounds = bounds.ok_or("The tree has no bounds, so it cannot be rendered.")?;
    let view = crate::preview::view_projection(
        bounds,
        size[0] as usize,
        size[1] as usize,
        crate::preview::DEFAULT_AZIMUTH,
    );
    let mut frames = Vec::with_capacity(Season::ALL.len());
    for (season, mesh, seasonal_materials) in built {
        let frame = render(&mesh, &seasonal_materials, view, size, Backdrop::Scene)?;
        frames.push((season, frame.image));
    }
    Ok(frames)
}

/// Render the same plant at all five growth stages with the real viewport
/// pipeline. All five share one camera frame built from the oldest tree, so
/// the seedling stands small beside the old tree, like the Growth window.
pub fn render_stages(
    params: &crate::model::TreeParams,
    materials: &Materials,
    growth: f32,
    size: [u32; 2],
) -> Result<Vec<(crate::tree::growth::GrowthStage, RgbaImage)>, String> {
    use crate::tree::growth::{GrowthStage, stage_params};
    let mut built = Vec::new();
    for stage in GrowthStage::ALL {
        let staged = stage_params(params, stage, 0.0);
        let mesh = crate::tree::generator::generate_level(&staged, 0, growth);
        built.push((stage, mesh));
    }
    let mut bounds: Option<crate::mesh::Bounds> = None;
    for (_, mesh) in &built {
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
    let bounds = bounds.ok_or("The tree has no bounds, so it cannot be rendered.")?;
    let view = crate::preview::view_projection(
        bounds,
        size[0] as usize,
        size[1] as usize,
        crate::preview::DEFAULT_AZIMUTH,
    );
    let mut frames = Vec::with_capacity(GrowthStage::ALL.len());
    for (stage, mesh) in built {
        let frame = render(&mesh, materials, view, size, Backdrop::Scene)?;
        frames.push((stage, frame.image));
    }
    Ok(frames)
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

/// Render the same plant at ages from 0 to its lifespan with the real
/// viewport pipeline. All frames share one camera frame built from the oldest
/// tree, so a seedling stands small beside the old tree.
pub fn render_ages(
    params: &crate::model::TreeParams,
    materials: &Materials,
    lifespan: f32,
    growth_rate: f32,
    growth: f32,
    size: [u32; 2],
) -> Result<Vec<(f32, RgbaImage)>, String> {
    use crate::tree::growth::{age_to_stage, stage_params};
    let lifespan = crate::tree::growth::clamp_lifespan(lifespan);
    let growth_rate = crate::tree::growth::clamp_growth_rate(growth_rate);
    let ages = age_preview_ages(lifespan, growth_rate, AGE_PREVIEW_SAMPLES);
    let mut built = Vec::with_capacity(ages.len());
    for &age in &ages {
        let (stage, blend) = age_to_stage(age, lifespan, growth_rate);
        let staged = stage_params(params, stage, blend);
        let mesh = crate::tree::generator::generate_level(&staged, 0, growth);
        built.push((age, mesh));
    }
    let mut bounds: Option<crate::mesh::Bounds> = None;
    for (_, mesh) in &built {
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
    let bounds = bounds.ok_or("The tree has no bounds, so it cannot be rendered.")?;
    let view = crate::preview::view_projection(
        bounds,
        size[0] as usize,
        size[1] as usize,
        crate::preview::DEFAULT_AZIMUTH,
    );
    let mut frames = Vec::with_capacity(built.len());
    for (age, mesh) in built {
        let frame = render(&mesh, materials, view, size, Backdrop::Scene)?;
        frames.push((age, frame.image));
    }
    Ok(frames)
}

/// Create the wgpu state that egui needs, with no window and no surface.
///
/// The same adapter path as the tree renderer is used, so a machine with a
/// software Vulkan driver can draw the interface offscreen.
pub fn headless_render_state() -> Result<RenderState, String> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
        backends: backends(),
        ..wgpu::InstanceDescriptor::new_without_display_handle()
    });
    let adapter = request_adapter(&instance, backends())?;
    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        label: Some("grove ui headless"),
        required_features: wgpu::Features::empty(),
        required_limits: adapter.limits(),
        experimental_features: Default::default(),
        memory_hints: Default::default(),
        trace: wgpu::Trace::Off,
    }))
    .map_err(|error| format!("Cannot create a GPU device for the UI: {error}"))?;

    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let renderer = eframe::egui_wgpu::Renderer::new(&device, format, Default::default());
    Ok(RenderState {
        adapter,
        available_adapters: Vec::new(),
        instance,
        device,
        queue,
        target_format: format,
        renderer: Arc::new(RwLock::new(renderer)),
    })
}

/// Backends to try. `WGPU_BACKEND` overrides this, like the rest of wgpu.
pub fn backends() -> wgpu::Backends {
    match std::env::var("WGPU_BACKEND") {
        Ok(value) => match value.trim().to_ascii_lowercase().as_str() {
            "vulkan" | "vk" => wgpu::Backends::VULKAN,
            "gl" | "gles" | "opengl" => wgpu::Backends::GL,
            "metal" => wgpu::Backends::METAL,
            "dx12" | "d3d12" => wgpu::Backends::DX12,
            "primary" => wgpu::Backends::PRIMARY,
            _ => wgpu::Backends::all(),
        },
        Err(_) => wgpu::Backends::all(),
    }
}

/// Same as [`render`], but with an explicit backend set. Tests use an empty set
/// to check the "no adapter" message without a fake renderer.
pub fn render_with_backends(
    tree: &TreeMesh,
    materials: &Materials,
    view_proj: Mat4,
    size: [u32; 2],
    backdrop: Backdrop,
    backends: wgpu::Backends,
) -> Result<GpuFrame, String> {
    let size = [size[0].clamp(1, 8192), size[1].clamp(1, 8192)];
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
        backends,
        ..wgpu::InstanceDescriptor::new_without_display_handle()
    });
    let adapter = request_adapter(&instance, backends)?;
    let info = adapter.get_info();
    let adapter_line = format!("{} ({:?}, {:?})", info.name, info.backend, info.device_type);

    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        label: Some("grove headless"),
        required_features: wgpu::Features::empty(),
        required_limits: adapter.limits(),
        experimental_features: Default::default(),
        memory_hints: Default::default(),
        trace: wgpu::Trace::Off,
    }))
    .map_err(|error| format!("Cannot create a GPU device on {adapter_line}: {error}"))?;

    let color = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("grove headless colour"),
        size: wgpu::Extent3d {
            width: size[0],
            height: size[1],
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: COLOR_FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let color_view = color.create_view(&wgpu::TextureViewDescriptor::default());
    let depth = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("grove headless depth"),
        size: wgpu::Extent3d {
            width: size[0],
            height: size[1],
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: DEPTH_FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    let depth_view = depth.create_view(&wgpu::TextureViewDescriptor::default());

    let mut renderer = SceneRenderer::new(&device, &queue);
    renderer.load_texture(&device, &queue, MaterialSlot::Bark, &materials.bark_texture)?;
    renderer.load_texture(
        &device,
        &queue,
        MaterialSlot::Leaves,
        &materials.leaf_texture,
    )?;
    renderer.upload_tree(&device, &queue, tree);
    renderer.draw(
        &device,
        &queue,
        view_proj,
        materials,
        DisplayMode::Lit,
        true,
        &color_view,
        &depth_view,
        backdrop,
        None,
        true,
        true,
        None,
    );

    let image = read_texture(&device, &queue, &color, size)?;
    Ok(GpuFrame {
        image,
        adapter: adapter_line,
    })
}

fn request_adapter(
    instance: &wgpu::Instance,
    backends: wgpu::Backends,
) -> Result<wgpu::Adapter, String> {
    // A measurement run needs the real card. `GROVE_GPU=hardware` skips the
    // software adapter, which would otherwise win every time it exists.
    let prefer_hardware = std::env::var("GROVE_GPU")
        .map(|value| value.eq_ignore_ascii_case("hardware"))
        .unwrap_or(false);
    // Prefer a CPU fallback adapter such as Mesa lavapipe when one exists, so a
    // machine without a GPU can still draw through the real pipeline.
    if !prefer_hardware {
        let software = wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::LowPower,
            force_fallback_adapter: true,
            compatible_surface: None,
            apply_limit_buckets: false,
        };
        if let Ok(adapter) = pollster::block_on(instance.request_adapter(&software)) {
            return Ok(adapter);
        }
    }
    let any = wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        force_fallback_adapter: false,
        compatible_surface: None,
        apply_limit_buckets: false,
    };
    pollster::block_on(instance.request_adapter(&any)).map_err(|error| {
        format!(
            "No GPU adapter for {backends:?}: {error}. Grove needs Vulkan, Metal, D3D12 or GL. \
             On a machine without a GPU, install a software Vulkan driver such as Mesa lavapipe \
             and point VK_ICD_FILENAMES at its lvp_icd.json."
        )
    })
}

/// Copy a texture back to an image. The texture must have `COPY_SRC` usage.
pub fn read_texture(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    texture: &wgpu::Texture,
    size: [u32; 2],
) -> Result<RgbaImage, String> {
    let unpadded = size[0] * 4;
    let padded = unpadded.div_ceil(256) * 256;
    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("grove headless readback"),
        size: (padded * size[1]) as u64,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });

    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("grove headless readback"),
    });
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &readback,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(padded),
                rows_per_image: Some(size[1]),
            },
        },
        wgpu::Extent3d {
            width: size[0],
            height: size[1],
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
        .map_err(|error| format!("The GPU did not finish the frame: {error}"))?;
    match receiver.recv() {
        Ok(Ok(())) => {}
        Ok(Err(error)) => return Err(format!("Cannot read the GPU image: {error}")),
        Err(error) => return Err(format!("Cannot read the GPU image: {error}")),
    }

    let data = slice
        .get_mapped_range()
        .map_err(|error| format!("Cannot read the GPU image: {error:?}"))?;
    let mut pixels = vec![0u8; (unpadded * size[1]) as usize];
    for row in 0..size[1] as usize {
        let source = row * padded as usize;
        let target = row * unpadded as usize;
        pixels[target..target + unpadded as usize]
            .copy_from_slice(&data[source..source + unpadded as usize]);
    }
    drop(data);
    readback.unmap();

    RgbaImage::from_raw(size[0], size[1], pixels)
        .ok_or_else(|| "The GPU image has the wrong size.".to_owned())
}
