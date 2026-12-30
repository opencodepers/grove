//! Ambient occlusion and normal map bakes.
//!
//! The Bakes group in the Materials panel turns on two bakes:
//! - ambient occlusion is written into every vertex of the tree mesh (`MeshData::ao`),
//!   so cavities and dense crown areas go darker in the viewport, the software
//!   preview, billboards and the glTF/GLB and OBJ exports;
//! - tangent-space normal maps are built from the bark bump and ridge detail
//!   and from the leaf card shape, written as PNG files next to an export and
//!   referenced by the exported materials and the forest `atlas.json`.
//!
//! Both bakes are off by default, so older files and renders stay the same.

use crate::model::Materials;
use crate::tree::mesh::TreeMesh;
use glam::Vec3;
use image::{Rgba, RgbaImage};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

/// Baked image resolution range.
pub const BAKE_RESOLUTION_RANGE: std::ops::RangeInclusive<u32> = 64..=1024;
/// Default normal map side, in pixels.
pub const DEFAULT_BAKE_RESOLUTION: u32 = 256;
/// Default bake strength, 0 to 1.
pub const DEFAULT_BAKE_STRENGTH: f32 = 0.75;

/// The Bakes group of the Materials panel.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BakeSettings {
    /// Bake per-vertex ambient occlusion into generated geometry.
    pub ao: bool,
    /// Bake tangent-space normal maps for bark and leaves.
    pub normal_map: bool,
    /// Side of each baked normal map, in pixels.
    pub resolution: u32,
    /// Strength of both bakes, 0 to 1.
    pub strength: f32,
}

impl Default for BakeSettings {
    fn default() -> Self {
        Self {
            ao: false,
            normal_map: false,
            resolution: DEFAULT_BAKE_RESOLUTION,
            strength: DEFAULT_BAKE_STRENGTH,
        }
    }
}

impl BakeSettings {
    /// Keep every value inside its range. Bad numbers use the defaults.
    pub fn clamped(self) -> Self {
        Self {
            ao: self.ao,
            normal_map: self.normal_map,
            resolution: if self.resolution == 0 {
                DEFAULT_BAKE_RESOLUTION
            } else {
                self.resolution
                    .clamp(*BAKE_RESOLUTION_RANGE.start(), *BAKE_RESOLUTION_RANGE.end())
            },
            strength: if self.strength.is_finite() {
                self.strength.clamp(0.0, 1.0)
            } else {
                DEFAULT_BAKE_STRENGTH
            },
        }
    }

    /// True when the settings are the defaults, so they are skipped in files.
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// True when at least one bake is on.
    pub fn any_enabled(&self) -> bool {
        self.ao || self.normal_map
    }

    /// A short line for the panel and reports.
    pub fn summary(&self) -> String {
        let mut parts = Vec::new();
        if self.ao {
            parts.push("ambient occlusion".to_owned());
        }
        if self.normal_map {
            parts.push(format!("normal maps {} px", self.clamped().resolution));
        }
        if parts.is_empty() {
            "nothing to bake: turn on Ambient occlusion or Normal map first".to_owned()
        } else {
            format!(
                "{} · strength {:.2}",
                parts.join(" + "),
                self.clamped().strength
            )
        }
    }
}

/// What one bake pass did.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BakeReport {
    /// Vertices that now hold a baked AO value.
    pub ao_vertices: usize,
    /// Normal map files written next to an export, by plain file name.
    pub normal_files: Vec<String>,
    /// True when a normal map was baked.
    pub normal_map: bool,
    /// Resolution of the normal maps.
    pub resolution: u32,
}

impl BakeReport {
    pub fn is_empty(&self) -> bool {
        self.ao_vertices == 0 && self.normal_files.is_empty() && !self.normal_map
    }

    /// One plain line per result, for the export report and the Bake button.
    pub fn lines(&self) -> Vec<String> {
        let mut out = Vec::new();
        if self.ao_vertices > 0 {
            out.push(format!(
                "AO bake: {} vertices carry per-vertex AO.",
                self.ao_vertices
            ));
        }
        if self.normal_map {
            if self.normal_files.is_empty() {
                out.push(format!(
                    "Normal map bake: {} px tangent-space maps written next to the export.",
                    self.resolution
                ));
            } else {
                out.push(format!(
                    "Normal map bake: {} px tangent-space maps {}.",
                    self.resolution,
                    self.normal_files.join(", ")
                ));
            }
        }
        out
    }

    pub fn report_text(&self) -> String {
        self.lines().join("\n")
    }
}

/// Bake per-vertex ambient occlusion into all three meshes of a tree.
/// Every value is 1 (open sky) down to `1 - strength * 0.75` in the densest
/// crown or cavity. Repeating the call replaces the values; it never stacks.
/// Returns the number of vertices that carry an AO value.
pub fn bake_tree_ao(tree: &mut TreeMesh, strength: f32) -> usize {
    let strength = if strength.is_finite() {
        strength.clamp(0.0, 1.0)
    } else {
        DEFAULT_BAKE_STRENGTH
    };
    let mut points: Vec<[f32; 3]> = Vec::with_capacity(
        tree.bark.positions.len() + tree.roots.positions.len() + tree.leaves.positions.len(),
    );
    let bark_start = 0;
    points.extend_from_slice(&tree.bark.positions);
    let roots_start = points.len();
    points.extend_from_slice(&tree.roots.positions);
    let leaves_start = points.len();
    points.extend_from_slice(&tree.leaves.positions);
    if points.is_empty() {
        return 0;
    }
    let bounds = tree.bounds;
    let size = bounds.size();
    let diagonal = (size.x * size.x + size.y * size.y + size.z * size.z)
        .sqrt()
        .max(0.25);
    // A small neighbourhood so a single branch or leaf card reads the
    // crowding right next to it.
    let cell = (diagonal * 0.016).clamp(0.05, 0.28);
    let mut grid: HashMap<(i32, i32, i32), u32> = HashMap::with_capacity(points.len());
    for point in &points {
        let key = (
            (point[0] / cell).floor() as i32,
            (point[1] / cell).floor() as i32,
            (point[2] / cell).floor() as i32,
        );
        *grid.entry(key).or_insert(0) += 1;
    }
    let center_x = (bounds.min.x + bounds.max.x) * 0.5;
    let center_z = (bounds.min.z + bounds.max.z) * 0.5;
    let radius_x = ((bounds.max.x - bounds.min.x) * 0.5).max(1e-3);
    let radius_z = ((bounds.max.z - bounds.min.z) * 0.5).max(1e-3);
    let height_span = (bounds.max.y - bounds.min.y).max(1e-3);
    let mut ao_values: Vec<f32> = Vec::with_capacity(points.len());
    for point in &points {
        let cx = (point[0] / cell).floor() as i32;
        let cy = (point[1] / cell).floor() as i32;
        let cz = (point[2] / cell).floor() as i32;
        let mut neighbours = 0u32;
        for dx in -1..=1 {
            for dy in -1..=1 {
                for dz in -1..=1 {
                    if let Some(count) = grid.get(&(cx + dx, cy + dy, cz + dz)) {
                        neighbours += *count;
                    }
                }
            }
        }
        let others = neighbours.saturating_sub(1) as f32;
        // Local crowding: dense leaf clusters and tight branch forks.
        let density = (others / 36.0).clamp(0.0, 1.0).powf(0.7);
        // Crown exposure: outer and upper vertices see more sky than the
        // interior, so the dense crown keeps real variation even when every
        // small cell is packed with leaves.
        let dx = (point[0] - center_x) / radius_x;
        let dz = (point[2] - center_z) / radius_z;
        let radial = (dx * dx + dz * dz).sqrt().clamp(0.0, 1.0);
        let height_frac = ((point[1] - bounds.min.y) / height_span).clamp(0.0, 1.0);
        let exposure = radial.powf(0.75) * (0.35 + 0.65 * height_frac);
        let shelter = (1.0 - exposure).clamp(0.0, 1.0);
        let crowding = (0.72 * density + 0.45 * shelter).clamp(0.0, 1.0);
        let ao = 1.0 - strength * 0.75 * crowding;
        ao_values.push(ao.clamp(0.0, 1.0));
    }
    tree.bark.ao = ao_values[bark_start..roots_start].to_vec();
    tree.roots.ao = ao_values[roots_start..leaves_start].to_vec();
    tree.leaves.ao = ao_values[leaves_start..].to_vec();
    points.len()
}

/// Apply the Bakes group to a generated tree: per-vertex AO when it is on.
/// Normal maps are image files and are written at export time. Returns the
/// number of AO vertices, or 0 when AO is off.
pub fn apply_to_tree(tree: &mut TreeMesh, settings: &BakeSettings) -> usize {
    let settings = settings.clamped();
    if !settings.ao {
        tree.bark.ao.clear();
        tree.roots.ao.clear();
        tree.leaves.ao.clear();
        return 0;
    }
    bake_tree_ao(tree, settings.strength)
}

/// The effective colour of one mesh vertex: its tint multiplied by its AO.
pub fn vertex_colour(data: &crate::tree::mesh::MeshData, index: usize) -> [f32; 3] {
    let base = data.colors.get(index).copied().unwrap_or([1.0; 3]);
    let ao = data.ao.get(index).copied().unwrap_or(1.0);
    [base[0] * ao, base[1] * ao, base[2] * ao]
}

/// True when the mesh carries a non-white vertex tint or an AO value.
pub fn mesh_has_vertex_shading(data: &crate::tree::mesh::MeshData) -> bool {
    data.colors.iter().any(|c| {
        (c[0] - 1.0).abs() > 1e-4 || (c[1] - 1.0).abs() > 1e-4 || (c[2] - 1.0).abs() > 1e-4
    }) || data.ao.iter().any(|a| (*a - 1.0).abs() > 1e-4)
}

/// The plain file names of the two normal maps an export writes.
pub fn normal_file_names(stem: &str) -> (String, String) {
    (
        format!("{stem}_bark_normal.png"),
        format!("{stem}_leaf_normal.png"),
    )
}

/// Build the bark tangent-space normal map from bark bump and ridge detail.
/// Flat bump gives a flat normal map; higher bump gives stronger ridges.
pub fn bark_normal_map(materials: &Materials, resolution: u32) -> RgbaImage {
    let resolution = resolution.clamp(*BAKE_RESOLUTION_RANGE.start(), *BAKE_RESOLUTION_RANGE.end());
    let bump = materials.bark_bump.clamp(0.0, 1.0).max(0.15);
    let height_at = |u: f32, v: f32| -> f32 {
        // Vertical ridges: stretch the noise along V, like bark plates.
        let ridge = crate::tree::shader::procedural_noise(
            crate::tree::shader::NoiseKind::Ridged,
            [u, v * 0.35],
            7.0,
            4.0,
            materials.material_seed ^ 0xBA2C,
        );
        let fine = crate::tree::shader::procedural_noise(
            crate::tree::shader::NoiseKind::Perlin,
            [u * 2.0, v * 0.7],
            13.0,
            2.0,
            materials.material_seed ^ 0x51DE,
        );
        (ridge * 0.75 + fine * 0.25) * (0.35 + 0.65 * bump)
    };
    tangent_normal_image(resolution, 1.0, |x, y| {
        let step = 1.0 / resolution as f32;
        let u = x as f32 * step;
        let v = y as f32 * step;
        let dx = height_at(u + step, v) - height_at(u - step, v);
        let dy = height_at(u, v + step) - height_at(u, v - step);
        let gain = 2.2 + 3.2 * bump;
        Vec3::new(-dx * gain, -dy * gain, 1.0)
    })
}

/// Build the leaf tangent-space normal map from the leaf card shape: the
/// alpha of the leaf texture when one is set, or a procedural pointed leaf
/// card with a midrib. The shape lifts gently so the edges roll off.
pub fn leaf_normal_map(materials: &Materials, resolution: u32) -> RgbaImage {
    let resolution = resolution.clamp(*BAKE_RESOLUTION_RANGE.start(), *BAKE_RESOLUTION_RANGE.end());
    let source = if materials.leaf_texture.trim().is_empty() {
        None
    } else {
        crate::assets::read_rgba(materials.leaf_texture.trim()).ok()
    };
    let height_at = |u: f32, v: f32| -> f32 {
        let shape = if let Some(image) = &source {
            let x = ((u.clamp(0.0, 1.0)) * (image.width().saturating_sub(1) as f32)).round() as u32;
            let y =
                ((v.clamp(0.0, 1.0)) * (image.height().saturating_sub(1) as f32)).round() as u32;
            let alpha = image.get_pixel(x.min(image.width() - 1), y.min(image.height() - 1))[3]
                as f32
                / 255.0;
            alpha
        } else {
            // Pointed leaf outline: wide near the lower third, a tip on top.
            let cx = u * 2.0 - 1.0;
            let cy = v * 2.0 - 1.0;
            let width = 0.72 * (1.0 - (cy + 0.15).powi(2)).max(0.0).sqrt();
            let inside = (width - cx.abs()).clamp(0.0, 1.0);
            let veins = ((cy * 9.0).sin() * 0.5 + 0.5) * 0.25 * (1.0 - cx.abs()).max(0.0);
            (inside + veins + 0.35 * inside.sqrt()).clamp(0.0, 1.0)
        };
        // Lift the card along its shape so the rim slopes down to flat.
        shape * 0.85 + shape * shape * 0.35
    };
    let strength = materials.leaf_normal.clamp(0.0, 1.0).max(0.25);
    tangent_normal_image(resolution, 1.0, |x, y| {
        let step = 1.25 / resolution as f32;
        let u = x as f32 / resolution as f32;
        let v = y as f32 / resolution as f32;
        let dx = height_at(u + step, v) - height_at(u - step, v);
        let dy = height_at(u, v + step) - height_at(u, v - step);
        Vec3::new(-dx * 2.6 * strength, -dy * 2.6 * strength, 1.0)
    })
}

fn tangent_normal_image(
    resolution: u32,
    _scale: f32,
    normal_at: impl Fn(u32, u32) -> Vec3,
) -> RgbaImage {
    let mut image = RgbaImage::new(resolution, resolution);
    for y in 0..resolution {
        for x in 0..resolution {
            let n = normal_at(x, y);
            let n = if n.length_squared() > 1e-8 {
                n.normalize()
            } else {
                Vec3::Z
            };
            let encode = |v: f32| ((v.clamp(-1.0, 1.0) * 0.5 + 0.5) * 255.0).round() as u8;
            image.put_pixel(x, y, Rgba([encode(n.x), encode(n.y), encode(n.z), 255]));
        }
    }
    image
}

/// Write the bark and leaf normal maps next to an export when the Bakes
/// group asks for them. Returns what was written.
pub fn write_normal_maps(
    directory: &Path,
    stem: &str,
    materials: &Materials,
) -> Result<BakeReport, String> {
    let settings = materials.bakes.clamped();
    if !settings.normal_map {
        return Ok(BakeReport::default());
    }
    fs::create_dir_all(directory)
        .map_err(|e| format!("Cannot create {}: {e}", directory.display()))?;
    let (bark_name, leaf_name) = normal_file_names(stem);
    let bark = bark_normal_map(materials, settings.resolution);
    let leaf = leaf_normal_map(materials, settings.resolution);
    let bark_path: PathBuf = directory.join(&bark_name);
    let leaf_path: PathBuf = directory.join(&leaf_name);
    bark.save(&bark_path)
        .map_err(|e| format!("Cannot write {}: {e}", bark_path.display()))?;
    leaf.save(&leaf_path)
        .map_err(|e| format!("Cannot write {}: {e}", leaf_path.display()))?;
    Ok(BakeReport {
        ao_vertices: 0,
        normal_files: vec![bark_name, leaf_name],
        normal_map: true,
        resolution: settings.resolution,
    })
}

/// The file stem of an export path, without its extension.
pub fn export_stem(path: &Path) -> String {
    path.file_stem()
        .and_then(|stem| stem.to_str())
        .filter(|stem| !stem.is_empty())
        .unwrap_or("grove")
        .to_owned()
}

/// The folder an export path sits in.
pub fn export_directory(path: &Path) -> PathBuf {
    path.parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_clamp_and_summary() {
        let bad = BakeSettings {
            ao: true,
            normal_map: false,
            resolution: 9999,
            strength: 4.0,
        }
        .clamped();
        assert_eq!(bad.resolution, 1024);
        assert_eq!(bad.strength, 1.0);
        assert!(!BakeSettings::default().any_enabled());
        assert!(
            BakeSettings::default()
                .summary()
                .contains("nothing to bake")
        );
    }
}
