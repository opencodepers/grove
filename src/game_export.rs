//! Game export: one self-contained `.glb` with LOD0, LOD1, LOD2 and a baked
//! billboard plane, plus the 2x2 billboard atlas PNG beside it.
//!
//! Each LOD has one mesh per material: a `bark` mesh and a `leaves` mesh named
//! `LOD0_bark`, `LOD0_leaves` and so on. The billboard is one mesh named
//! `Billboard`. Every mesh has one primitive, one material, positions, normals,
//! UVs, vertex colours and triangle indices.

use crate::export::gltf::to_glb;
use crate::generator::generate_game_lods;
use crate::impostor::{self, ImpostorAtlas};
use crate::mesh::{Bounds, MeshData, TreeMesh};
use crate::model::{Materials, TreeParams};
use glam::Vec3;
use image::RgbaImage;
use serde_json::{Value, json};
use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, channel};

/// Names of the three mesh LODs, in order.
pub const LOD_NAMES: [&str; 3] = ["LOD0", "LOD1", "LOD2"];
/// Default amount of branch and leaf drop between the LODs.
pub const DEFAULT_DROP: f32 = 0.5;

const COMPONENT_FLOAT: u32 = 5126;
const COMPONENT_UINT32: u32 = 5125;
const TARGET_ARRAY: u32 = 34962;
const TARGET_ELEMENT: u32 = 34963;

/// Output formats for the game export.
///
/// Only glTF binary is written today. Add other variants here and a match arm
/// in [`export_game_with`] when more formats are added.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GameExportFormat {
    Glb,
}

impl GameExportFormat {
    pub const ALL: [GameExportFormat; 1] = [GameExportFormat::Glb];

    pub fn label(self) -> &'static str {
        match self {
            GameExportFormat::Glb => "glTF 2.0 (.glb)",
        }
    }

    pub fn extension(self) -> &'static str {
        match self {
            GameExportFormat::Glb => "glb",
        }
    }
}

/// What to write from the game export panel.
#[derive(Clone, Debug)]
pub struct GameExportOptions {
    /// Full path of the `.glb` file to write.
    pub path: PathBuf,
    pub format: GameExportFormat,
    pub lod0: bool,
    pub lod1: bool,
    pub lod2: bool,
    pub billboard: bool,
    /// 0.0 keeps full detail on every LOD; 1.0 drops the most.
    pub drop: f32,
}

impl GameExportOptions {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self {
            path: path.into(),
            format: GameExportFormat::Glb,
            lod0: true,
            lod1: true,
            lod2: true,
            billboard: true,
            drop: DEFAULT_DROP,
        }
    }

    pub fn has_output(&self) -> bool {
        self.lod0 || self.lod1 || self.lod2 || self.billboard
    }
}

/// Triangle and vertex counts for one LOD in a game export.
#[derive(Clone, Debug, PartialEq)]
pub struct GameLodReport {
    pub name: &'static str,
    pub triangles: usize,
    pub bark_triangles: usize,
    pub leaf_triangles: usize,
    pub vertices: usize,
}

/// What one game export wrote.
#[derive(Clone, Debug)]
pub struct GameExportReport {
    pub glb_path: PathBuf,
    pub atlas_path: Option<PathBuf>,
    pub lods: Vec<GameLodReport>,
    pub billboard_triangles: Option<usize>,
    pub mesh_count: usize,
    pub material_count: usize,
    pub bytes: usize,
}

impl GameExportReport {
    /// One line for the result label: the file path and the triangle counts.
    pub fn summary(&self) -> String {
        let mut parts = vec![format!("Saved {}", self.glb_path.display())];
        for lod in &self.lods {
            parts.push(format!(
                "{} {} tris ({} leaf)",
                lod.name, lod.triangles, lod.leaf_triangles
            ));
        }
        if let Some(triangles) = self.billboard_triangles {
            parts.push(format!("Billboard {triangles} tris"));
        }
        if let Some(atlas) = &self.atlas_path {
            if let Some(name) = atlas.file_name().and_then(|name| name.to_str()) {
                parts.push(format!("atlas {name}"));
            }
        }
        parts.join(" · ")
    }
}

/// One message from the game export worker.
#[derive(Debug)]
pub enum GameExportEvent {
    Progress(String),
    Done(Result<GameExportReport, String>),
}

/// A game export running on a worker thread.
pub struct GameExportJob {
    pub rx: Receiver<GameExportEvent>,
    pub running: Arc<AtomicBool>,
}

/// Start a game export on a worker thread. Progress and the result arrive on
/// the returned receiver.
pub fn start_job(
    options: GameExportOptions,
    params: TreeParams,
    materials: Materials,
    growth: f32,
) -> GameExportJob {
    let (tx, rx) = channel();
    let running = Arc::new(AtomicBool::new(true));
    let flag = running.clone();
    std::thread::spawn(move || {
        let result = export_game_with(&options, &params, &materials, growth, |message| {
            let _ = tx.send(GameExportEvent::Progress(message.to_owned()));
        });
        let _ = tx.send(GameExportEvent::Done(result));
        flag.store(false, Ordering::SeqCst);
    });
    GameExportJob { rx, running }
}

/// Export the selected tree to a `.glb` with its LODs and billboard atlas.
pub fn export_game(
    options: &GameExportOptions,
    params: &TreeParams,
    materials: &Materials,
    growth: f32,
) -> Result<GameExportReport, String> {
    export_game_with(options, params, materials, growth, |_| {})
}

/// The same, with a progress callback for the export panel.
pub fn export_game_with<F: FnMut(&str)>(
    options: &GameExportOptions,
    params: &TreeParams,
    materials: &Materials,
    growth: f32,
    mut progress: F,
) -> Result<GameExportReport, String> {
    if !options.has_output() {
        return Err("Tick at least one LOD or the billboard.".to_owned());
    }
    let file_name_ok = options
        .path
        .file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| !name.trim().is_empty());
    if !file_name_ok {
        return Err("Enter a file path for the export.".to_owned());
    }
    let glb_path = match options.format {
        GameExportFormat::Glb => ensure_glb_extension(&options.path),
    };
    let parent = glb_path
        .parent()
        .filter(|path| !path.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent)
        .map_err(|e| format!("Cannot create the export folder {}: {e}", parent.display()))?;
    let stem = glb_path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .filter(|stem| !stem.is_empty())
        .unwrap_or("tree")
        .to_owned();
    let atlas_name = format!("{stem}_atlas.png");
    let atlas_path = glb_path.with_file_name(&atlas_name);

    progress("Building LOD0, LOD1 and LOD2…");
    let drop = if options.drop.is_finite() {
        options.drop.clamp(0.0, 1.0)
    } else {
        DEFAULT_DROP
    };
    let meshes = generate_game_lods(params, growth, drop);
    let selected = [options.lod0, options.lod1, options.lod2];

    let mut buffer = MeshBuffer::new();
    let mut meshes_json: Vec<Value> = Vec::new();
    let mut nodes_json: Vec<Value> = Vec::new();
    let mut roots: Vec<usize> = Vec::new();
    let mut lod_reports: Vec<GameLodReport> = Vec::new();

    for (level, lod_name) in LOD_NAMES.iter().enumerate() {
        if !selected[level] {
            continue;
        }
        let mesh = &meshes[level];
        if mesh.is_empty() {
            continue;
        }
        let parent_index = nodes_json.len();
        nodes_json.push(json!({ "name": lod_name }));
        let mut children: Vec<usize> = Vec::new();
        let mut bark_triangles = 0usize;
        let mut leaf_triangles = 0usize;
        let mut vertices = 0usize;
        for (part_name, data, part, material_index) in [
            ("bark", &mesh.bark, Part::Bark, 0usize),
            ("leaves", &mesh.leaves, Part::Leaves, 1usize),
        ] {
            if data.is_empty() {
                continue;
            }
            let primitive = push_geometry(
                &mut buffer,
                data,
                &mesh.bounds,
                materials,
                part,
                material_index,
            )?;
            let mesh_name = format!("{lod_name}_{part_name}");
            let mesh_index = meshes_json.len();
            meshes_json.push(json!({
                "name": mesh_name,
                "primitives": [primitive],
            }));
            let child_index = nodes_json.len();
            nodes_json.push(json!({
                "name": mesh_name,
                "mesh": mesh_index,
            }));
            children.push(child_index);
            let triangles = data.triangle_count();
            match part {
                Part::Bark => bark_triangles = triangles,
                Part::Leaves => leaf_triangles = triangles,
                Part::Billboard => {}
            }
            vertices += data.vertex_count();
        }
        if children.is_empty() {
            nodes_json.pop();
            continue;
        }
        nodes_json[parent_index]["children"] = json!(children);
        roots.push(parent_index);
        lod_reports.push(GameLodReport {
            name: lod_name,
            triangles: bark_triangles + leaf_triangles,
            bark_triangles,
            leaf_triangles,
            vertices,
        });
    }

    let mut images: Vec<Value> = Vec::new();
    let mut textures: Vec<Value> = Vec::new();
    let mut samplers: Vec<Value> = Vec::new();
    let bark_texture = add_material_texture(
        &mut buffer,
        &mut images,
        &mut textures,
        &mut samplers,
        materials.bark_texture.trim(),
    )?;
    // One 2x2 leaf atlas image feeds the glTF colour, normal and roughness maps.
    let leaf_atlas = if materials.leaf_texture.trim().is_empty() {
        None
    } else {
        Some(crate::tree::leaf_atlas::LeafAtlas::from_path(
            materials.leaf_texture.trim(),
        )?)
    };
    let leaf_texture = match &leaf_atlas {
        Some(atlas) => add_image_texture(
            &mut buffer,
            &mut images,
            &mut textures,
            &mut samplers,
            &atlas.image,
            "image/png",
        )?,
        None => None,
    };
    let leaf_normal = match &leaf_atlas {
        Some(atlas) => add_image_texture(
            &mut buffer,
            &mut images,
            &mut textures,
            &mut samplers,
            &atlas.normal,
            "image/png",
        )?,
        None => None,
    };
    let leaf_roughness = match &leaf_atlas {
        Some(atlas) => add_image_texture(
            &mut buffer,
            &mut images,
            &mut textures,
            &mut samplers,
            &atlas.roughness,
            "image/png",
        )?,
        None => None,
    };

    let mut bark_pbr = json!({
        "baseColorFactor": color_factor(materials.linear_bark()),
        "metallicFactor": 0.0,
        "roughnessFactor": 0.9,
    });
    if let Some(index) = bark_texture {
        bark_pbr["baseColorTexture"] = json!({ "index": index });
    }
    let mut leaf_pbr = json!({
        "baseColorFactor": color_factor(materials.linear_leaves()),
        "metallicFactor": 0.0,
        "roughnessFactor": 0.75,
    });
    if let Some(index) = leaf_texture {
        leaf_pbr["baseColorTexture"] = json!({ "index": index });
    }
    if let Some(index) = leaf_roughness {
        leaf_pbr["metallicRoughnessTexture"] = json!({ "index": index });
        leaf_pbr["roughnessFactor"] = json!(1.0);
    }
    let mut leaf_material = json!({
        "name": "leaves",
        "pbrMetallicRoughness": leaf_pbr,
        "doubleSided": materials.two_sided,
        "alphaMode": "MASK",
        "alphaCutoff": materials.cutout.clamp(0.01, 0.99),
    });
    if let Some(index) = leaf_normal {
        leaf_material["normalTexture"] = json!({ "index": index });
    }
    let mut materials_json = vec![
        json!({
            "name": "bark",
            "pbrMetallicRoughness": bark_pbr,
            "doubleSided": false,
        }),
        leaf_material,
    ];

    let mut billboard_triangles = None;
    if options.billboard {
        progress("Baking 2x2 billboard atlas…");
        let atlas = impostor::bake(&meshes[0], materials)?;
        save_atlas(&atlas.image, &atlas_path)?;
        let plane = billboard_plane(&meshes[0].bounds, &atlas);
        let primitive = push_geometry(
            &mut buffer,
            &plane.leaves,
            &plane.bounds,
            materials,
            Part::Billboard,
            2,
        )?;
        let mesh_index = meshes_json.len();
        meshes_json.push(json!({
            "name": "Billboard",
            "primitives": [primitive],
        }));
        let node_index = nodes_json.len();
        nodes_json.push(json!({
            "name": "Billboard",
            "mesh": mesh_index,
        }));
        roots.push(node_index);

        let image_index = images.len();
        images.push(json!({ "uri": atlas_name }));
        samplers.push(json!({
            "magFilter": 9729,
            "minFilter": 9987,
            "wrapS": 33071,
            "wrapT": 33071,
        }));
        let sampler_index = samplers.len() - 1;
        textures.push(json!({
            "sampler": sampler_index,
            "source": image_index,
        }));
        let texture_index = textures.len() - 1;
        materials_json.push(json!({
            "name": "billboard",
            "pbrMetallicRoughness": {
                "baseColorFactor": [1.0, 1.0, 1.0, 1.0],
                "baseColorTexture": { "index": texture_index },
                "metallicFactor": 0.0,
                "roughnessFactor": 1.0,
            },
            "doubleSided": true,
            "alphaMode": "MASK",
            "alphaCutoff": 0.5,
        }));
        billboard_triangles = Some(plane.triangle_count());
    }

    if roots.is_empty() {
        return Err("The selected LODs have no triangles to export.".to_owned());
    }

    let (accessors, buffer_views, bin) = buffer.finish();
    let mut document = json!({
        "asset": {
            "version": "2.0",
            "generator": concat!("Grove ", env!("CARGO_PKG_VERSION")),
        },
        "scene": 0,
        "scenes": [{ "nodes": roots }],
        "nodes": nodes_json,
        "meshes": meshes_json,
        "materials": materials_json,
        "accessors": accessors,
        "bufferViews": buffer_views,
        "buffers": [{ "byteLength": bin.len() }],
    });
    if !images.is_empty() {
        document["images"] = json!(images);
        document["textures"] = json!(textures);
        document["samplers"] = json!(samplers);
    }
    let bytes = to_glb(&document, &bin)?;
    progress(&format!("Writing {}…", glb_path.display()));
    fs::write(&glb_path, &bytes)
        .map_err(|e| format!("Cannot write {}: {e}", glb_path.display()))?;

    Ok(GameExportReport {
        glb_path,
        atlas_path: if billboard_triangles.is_some() {
            Some(atlas_path)
        } else {
            None
        },
        lods: lod_reports,
        billboard_triangles,
        mesh_count: meshes_json.len(),
        material_count: materials_json.len(),
        bytes: bytes.len(),
    })
}

/// A single billboard plane over the full tree bounds. It samples the front
/// cell of the 2x2 atlas and faces +Z.
pub fn billboard_plane(bounds: &Bounds, atlas: &ImpostorAtlas) -> TreeMesh {
    let center = bounds.center();
    let width = atlas.world_width.max(0.001);
    let height = atlas.world_height.max(0.001);
    let min_x = center.x - width * 0.5;
    let max_x = center.x + width * 0.5;
    let min_y = bounds.min.y;
    let max_y = min_y + height;
    let z = center.z;
    let [u0, v0, u1, v1] = atlas.front_uv();
    let corners = [
        (Vec3::new(min_x, min_y, z), [u0, v1]),
        (Vec3::new(max_x, min_y, z), [u1, v1]),
        (Vec3::new(max_x, max_y, z), [u1, v0]),
        (Vec3::new(min_x, max_y, z), [u0, v0]),
    ];
    let mut leaves = MeshData::default();
    for (position, uv) in corners {
        leaves.positions.push(position.to_array());
        leaves.normals.push([0.0, 0.0, 1.0]);
        leaves.uvs.push(uv);
        leaves.sway.push(0.0);
        leaves.phase.push(0.0);
        leaves.pivots.push([min_x, min_y, z]);
        leaves.trunk.push(0.0);
        leaves.sway_response.push(1.0);
        leaves.flutter_response.push(1.0);
    }
    leaves.indices.extend_from_slice(&[0, 1, 2, 0, 2, 3]);
    let plane_bounds = Bounds::from_meshes(&[&leaves]);
    TreeMesh {
        bark: MeshData::default(),
        roots: MeshData::default(),
        leaves,
        bounds: plane_bounds,
        skeleton: Default::default(),
        bark_tube: Vec::new(),
        leaf_tube: Vec::new(),
    }
}

fn ensure_glb_extension(path: &Path) -> PathBuf {
    match path.extension().and_then(|ext| ext.to_str()) {
        Some(ext) if ext.eq_ignore_ascii_case("glb") => path.to_path_buf(),
        _ => path.with_extension("glb"),
    }
}

fn save_atlas(image: &RgbaImage, path: &Path) -> Result<(), String> {
    let mut png = Cursor::new(Vec::new());
    image
        .write_to(&mut png, image::ImageFormat::Png)
        .map_err(|e| format!("Cannot encode the billboard atlas: {e}"))?;
    fs::write(path, png.into_inner()).map_err(|e| format!("Cannot write {}: {e}", path.display()))
}

fn read_texture(path: &str) -> Result<(Vec<u8>, &'static str), String> {
    let bytes = crate::assets::read_bytes(path)?;
    let extension = Path::new(path)
        .extension()
        .and_then(|ext| ext.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let mime = match extension.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        _ if bytes.starts_with(&[0x89, b'P', b'N', b'G']) => "image/png",
        _ if bytes.starts_with(&[0xFF, 0xD8]) => "image/jpeg",
        _ => return Err(format!("Texture {path} is not a PNG or JPEG image.")),
    };
    Ok((bytes, mime))
}

fn add_material_texture(
    buffer: &mut MeshBuffer,
    images: &mut Vec<Value>,
    textures: &mut Vec<Value>,
    samplers: &mut Vec<Value>,
    path: &str,
) -> Result<Option<usize>, String> {
    if path.is_empty() {
        return Ok(None);
    }
    let (bytes, mime) = read_texture(path)?;
    add_encoded_texture(buffer, images, textures, samplers, &bytes, mime)
}

fn add_image_texture(
    buffer: &mut MeshBuffer,
    images: &mut Vec<Value>,
    textures: &mut Vec<Value>,
    samplers: &mut Vec<Value>,
    image: &RgbaImage,
    mime: &str,
) -> Result<Option<usize>, String> {
    let mut png = Cursor::new(Vec::new());
    image
        .write_to(&mut png, image::ImageFormat::Png)
        .map_err(|e| format!("Cannot encode a generated atlas image: {e}"))?;
    add_encoded_texture(buffer, images, textures, samplers, &png.into_inner(), mime)
}

fn add_encoded_texture(
    buffer: &mut MeshBuffer,
    images: &mut Vec<Value>,
    textures: &mut Vec<Value>,
    samplers: &mut Vec<Value>,
    bytes: &[u8],
    mime: &str,
) -> Result<Option<usize>, String> {
    let view = buffer.add_view(bytes, None);
    let image_index = images.len();
    images.push(json!({ "bufferView": view, "mimeType": mime }));
    samplers.push(json!({
        "magFilter": 9729,
        "minFilter": 9987,
        "wrapS": 10497,
        "wrapT": 10497,
    }));
    let sampler_index = samplers.len() - 1;
    textures.push(json!({
        "sampler": sampler_index,
        "source": image_index,
    }));
    Ok(Some(textures.len() - 1))
}

fn color_factor(color: [f32; 3]) -> Value {
    json!([
        color[0].clamp(0.0, 1.0),
        color[1].clamp(0.0, 1.0),
        color[2].clamp(0.0, 1.0),
        1.0
    ])
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Part {
    Bark,
    Leaves,
    Billboard,
}

fn push_geometry(
    buffer: &mut MeshBuffer,
    data: &MeshData,
    bounds: &Bounds,
    materials: &Materials,
    part: Part,
    material_index: usize,
) -> Result<Value, String> {
    let count = data.positions.len();
    if count == 0 {
        return Err("An exported mesh part is empty.".to_owned());
    }
    if data.indices.len() % 3 != 0 {
        return Err("The mesh index list is not a list of triangles.".to_owned());
    }
    if data.indices.iter().any(|&index| index as usize >= count) {
        return Err("The mesh has an index outside its vertex list.".to_owned());
    }

    let mut positions = Vec::with_capacity(count);
    let mut normals = Vec::with_capacity(count);
    let mut uvs = Vec::with_capacity(count);
    let mut colors = Vec::with_capacity(count);
    for index in 0..count {
        let position = data.positions[index];
        if !position.iter().all(|value| value.is_finite()) {
            return Err("The mesh has a non-finite vertex position.".to_owned());
        }
        positions.push(position);

        let raw_normal = data.normals.get(index).copied().unwrap_or([0.0, 1.0, 0.0]);
        let normal = Vec3::from_array(raw_normal);
        let normal = if normal.is_finite() && normal.length_squared() > 1e-8 {
            normal.normalize().to_array()
        } else {
            [0.0, 1.0, 0.0]
        };
        normals.push(normal);

        let raw_uv = data.uvs.get(index).copied().unwrap_or([0.0, 0.0]);
        let raw_uv = if raw_uv.iter().all(|value| value.is_finite()) {
            raw_uv
        } else {
            [0.0, 0.0]
        };
        uvs.push(match part {
            Part::Bark => [
                raw_uv[0] * materials.bark_tiling.max(0.01),
                raw_uv[1] * materials.bark_tiling.max(0.01),
            ],
            Part::Leaves => leaf_uv(raw_uv, materials),
            Part::Billboard => raw_uv,
        });

        let tint = data.colors.get(index).copied().unwrap_or([1.0; 3]);
        let colour = match part {
            Part::Billboard => [1.0, 1.0, 1.0, 1.0],
            Part::Bark => vertex_colour(position, bounds, false),
            Part::Leaves => vertex_colour(position, bounds, true),
        };
        colors.push([
            (colour[0] * tint[0]).clamp(0.0, 1.0),
            (colour[1] * tint[1]).clamp(0.0, 1.0),
            (colour[2] * tint[2]).clamp(0.0, 1.0),
            1.0,
        ]);
    }

    let position_accessor = buffer.push_vec3(&positions, true);
    let normal_accessor = buffer.push_vec3(&normals, false);
    let uv_accessor = buffer.push_vec2(&uvs);
    let color_accessor = buffer.push_vec4(&colors);
    let indices_accessor = buffer.push_indices(&data.indices);
    Ok(json!({
        "attributes": {
            "POSITION": position_accessor,
            "NORMAL": normal_accessor,
            "TEXCOORD_0": uv_accessor,
            "COLOR_0": color_accessor,
        },
        "indices": indices_accessor,
        "material": material_index,
        "mode": 4,
    }))
}

fn leaf_uv(uv: [f32; 2], materials: &Materials) -> [f32; 2] {
    let tiling = materials.leaf_tiling.max(0.01);
    let fract = |value: f32| value - value.floor();
    if let Some(rect) = materials.uv_rect {
        if rect[2] > rect[0] && rect[3] > rect[1] {
            return [
                rect[0] + fract(uv[0] * tiling) * (rect[2] - rect[0]),
                rect[1] + fract(uv[1] * tiling) * (rect[3] - rect[1]),
            ];
        }
    }
    // The leaf geometry already sits in its own cell of the 2x2 atlas.
    let scaled_u = uv[0] * 2.0;
    let scaled_v = uv[1] * 2.0;
    let local_u = scaled_u - scaled_u.floor();
    let local_v = scaled_v - scaled_v.floor();
    if let Some(cell) = materials.atlas_cell {
        let column = (cell % 2) as f32;
        let row = ((cell / 2) % 2) as f32;
        return [
            (column + fract(local_u * tiling)) * 0.5,
            (row + fract(local_v * tiling)) * 0.5,
        ];
    }
    let column = scaled_u.floor();
    let row = scaled_v.floor().clamp(0.0, 1.0);
    [
        (column + fract(local_u * tiling)) * 0.5,
        (row + fract(local_v * tiling)) * 0.5,
    ]
}

fn vertex_colour(position: [f32; 3], bounds: &Bounds, leaf: bool) -> [f32; 4] {
    let height = (bounds.max.y - bounds.min.y).max(1e-4);
    let t = ((position[1] - bounds.min.y) / height).clamp(0.0, 1.0);
    let base = if leaf { 0.82 } else { 0.70 };
    let wave = 0.04 * (position[0] * 2.9 + position[2] * 3.7).sin();
    let shade = (base + (1.0 - base) * t + wave).clamp(0.0, 1.0);
    [shade, shade, shade, 1.0]
}

struct MeshBuffer {
    bin: Vec<u8>,
    views: Vec<Value>,
    accessors: Vec<Value>,
}

impl MeshBuffer {
    fn new() -> Self {
        Self {
            bin: Vec::new(),
            views: Vec::new(),
            accessors: Vec::new(),
        }
    }

    fn align4(&mut self) {
        while self.bin.len() % 4 != 0 {
            self.bin.push(0);
        }
    }

    fn add_view(&mut self, bytes: &[u8], target: Option<u32>) -> usize {
        self.align4();
        let offset = self.bin.len();
        self.bin.extend_from_slice(bytes);
        self.align4();
        let mut view = json!({
            "buffer": 0,
            "byteOffset": offset,
            "byteLength": bytes.len(),
        });
        if let Some(target) = target {
            view["target"] = json!(target);
        }
        self.views.push(view);
        self.views.len() - 1
    }

    fn push_vec3(&mut self, values: &[[f32; 3]], with_bounds: bool) -> usize {
        let mut bytes = Vec::with_capacity(values.len() * 12);
        for value in values {
            for channel in value {
                bytes.extend_from_slice(&channel.to_le_bytes());
            }
        }
        let view = self.add_view(&bytes, Some(TARGET_ARRAY));
        let mut accessor = json!({
            "bufferView": view,
            "componentType": COMPONENT_FLOAT,
            "count": values.len(),
            "type": "VEC3",
        });
        if with_bounds {
            let mut min = [f32::INFINITY; 3];
            let mut max = [f32::NEG_INFINITY; 3];
            for value in values {
                for index in 0..3 {
                    min[index] = min[index].min(value[index]);
                    max[index] = max[index].max(value[index]);
                }
            }
            accessor["min"] = json!(min);
            accessor["max"] = json!(max);
        }
        self.accessors.push(accessor);
        self.accessors.len() - 1
    }

    fn push_vec2(&mut self, values: &[[f32; 2]]) -> usize {
        let mut bytes = Vec::with_capacity(values.len() * 8);
        for value in values {
            for channel in value {
                bytes.extend_from_slice(&channel.to_le_bytes());
            }
        }
        let view = self.add_view(&bytes, Some(TARGET_ARRAY));
        self.accessors.push(json!({
            "bufferView": view,
            "componentType": COMPONENT_FLOAT,
            "count": values.len(),
            "type": "VEC2",
        }));
        self.accessors.len() - 1
    }

    fn push_vec4(&mut self, values: &[[f32; 4]]) -> usize {
        let mut bytes = Vec::with_capacity(values.len() * 16);
        for value in values {
            for channel in value {
                bytes.extend_from_slice(&channel.to_le_bytes());
            }
        }
        let view = self.add_view(&bytes, Some(TARGET_ARRAY));
        self.accessors.push(json!({
            "bufferView": view,
            "componentType": COMPONENT_FLOAT,
            "count": values.len(),
            "type": "VEC4",
        }));
        self.accessors.len() - 1
    }

    fn push_indices(&mut self, indices: &[u32]) -> usize {
        let mut bytes = Vec::with_capacity(indices.len() * 4);
        for index in indices {
            bytes.extend_from_slice(&index.to_le_bytes());
        }
        let view = self.add_view(&bytes, Some(TARGET_ELEMENT));
        self.accessors.push(json!({
            "bufferView": view,
            "componentType": COMPONENT_UINT32,
            "count": indices.len(),
            "type": "SCALAR",
        }));
        self.accessors.len() - 1
    }

    fn finish(self) -> (Vec<Value>, Vec<Value>, Vec<u8>) {
        (self.accessors, self.views, self.bin)
    }
}
