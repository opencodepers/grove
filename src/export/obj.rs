//! Wavefront OBJ + MTL export. One object per material.
//!
//! If a material has a texture, the image is copied next to the OBJ and added
//! to the MTL with `map_Kd` (and `map_d` for the leaf alpha).

use crate::mesh::{MeshData, TreeMesh};
use crate::model::Materials;
use std::fmt::Write as _;
use std::fs;
use std::path::Path;

/// Write `path` plus a material library and any texture images next to it.
pub fn export_obj(path: &Path, mesh: &TreeMesh, materials: &Materials) -> Result<(), String> {
    export_obj_scene(path, mesh, None, materials)
}

/// Write the single-tree scene to OBJ: the tree plus the ground props (grass
/// tufts, rocks and stones) when they are given. The props go out as two extra
/// objects with vertex colours and their own flat materials.
pub fn export_obj_scene(
    path: &Path,
    mesh: &TreeMesh,
    props: Option<&crate::tree::props::GroundPropsMesh>,
    materials: &Materials,
) -> Result<(), String> {
    let props = props.filter(|props| !props.is_empty());
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("grove");
    let mtl_name = format!("{stem}.mtl");
    let mtl_path = path.with_file_name(&mtl_name);
    let directory = path.parent().unwrap_or_else(|| Path::new("."));

    let bark_map = copy_texture(&materials.bark_texture, directory, &format!("{stem}_bark"))?;
    // The leaves use the 2x2 leaf atlas image, the same one the renderer uses.
    // The leaf UVs already point into their atlas cells.
    let leaf_map = if materials.leaf_texture.trim().is_empty() {
        None
    } else {
        let atlas = crate::tree::leaf_atlas::LeafAtlas::from_path(materials.leaf_texture.trim())?;
        let name = format!("{stem}_leaves.png");
        atlas
            .image
            .save(directory.join(&name))
            .map_err(|e| format!("Cannot write leaf atlas {name}: {e}"))?;
        Some(name)
    };

    let obj = obj_text_scene_with_snow_load(
        mesh,
        props,
        &mtl_name,
        materials.snow,
        materials.snow_weight,
    );
    fs::write(path, obj).map_err(|e| format!("Cannot write {}: {e}", path.display()))?;
    let bake_report = crate::tree::bake::write_normal_maps(directory, stem, materials)?;
    let bark_normal = bake_report.normal_files.first().map(String::as_str);
    let leaf_normal = bake_report.normal_files.get(1).map(String::as_str);
    let mut mtl = mtl_text_with_normals(
        materials,
        bark_map.as_deref(),
        leaf_map.as_deref(),
        materials.snow,
        bark_normal,
        leaf_normal,
    );
    if let Some(props) = props {
        if !props.grass.is_empty() {
            push_prop_mtl(&mut mtl, "GroundGrass", [0.31, 0.48, 0.14], 0.7);
        }
        if !props.rocks.is_empty() {
            push_prop_mtl(&mut mtl, "GroundRocks", [0.56, 0.54, 0.50], 0.86);
        }
    }
    fs::write(&mtl_path, mtl).map_err(|e| format!("Cannot write {}: {e}", mtl_path.display()))?;
    Ok(())
}

/// One flat MTL material for a prop object. The real colour is in the vertex
/// colours that ride along with the `v` lines.
pub(crate) fn push_prop_mtl(out: &mut String, name: &str, kd: [f32; 3], roughness: f32) {
    let ns = (1.0 - roughness).clamp(0.0, 1.0) * 200.0;
    let _ = writeln!(out, "\nnewmtl {name}");
    let _ = writeln!(out, "Ka 0.000000 0.000000 0.000000");
    write_color(out, kd);
    let _ = writeln!(out, "Ks 0.020000 0.020000 0.020000");
    let _ = writeln!(out, "Ns {ns:.1}");
    let _ = writeln!(out, "d 1.000000");
    let _ = writeln!(out, "illum 1");
}

fn copy_texture(source: &str, directory: &Path, base: &str) -> Result<Option<String>, String> {
    let source = source.trim();
    if source.is_empty() {
        return Ok(None);
    }
    let source_path = Path::new(source);
    let extension = source_path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase());
    let extension = match extension.as_deref() {
        Some("png") => "png",
        Some("jpg") | Some("jpeg") => "jpg",
        _ => return Err(format!("Texture {source} is not a PNG or JPEG image.")),
    };
    let name = format!("{base}.{extension}");
    fs::copy(source_path, directory.join(&name))
        .map_err(|e| format!("Cannot copy texture {source}: {e}"))?;
    Ok(Some(name))
}

pub fn obj_text(mesh: &TreeMesh, mtl_name: &str) -> String {
    obj_text_with_snow(mesh, mtl_name, 0.0)
}

/// The OBJ text with a snow amount: upward-facing bark and leaf triangles use
/// the `Snow` material when the amount is above zero.
pub fn obj_text_with_snow(mesh: &TreeMesh, mtl_name: &str, snow: f32) -> String {
    obj_text_scene_with_snow(mesh, None, mtl_name, snow)
}

/// The OBJ text of the single-tree scene: the tree plus the ground props when
/// they are given.
pub fn obj_text_scene_with_snow(
    mesh: &TreeMesh,
    props: Option<&crate::tree::props::GroundPropsMesh>,
    mtl_name: &str,
    snow: f32,
) -> String {
    obj_text_scene_with_snow_load(mesh, props, mtl_name, snow, 0.0)
}

/// The OBJ text of the scene with a snow amount and the snow load weight the
/// geometry was bent with. The weight is written as a comment so tools can
/// read it.
pub fn obj_text_scene_with_snow_load(
    mesh: &TreeMesh,
    props: Option<&crate::tree::props::GroundPropsMesh>,
    mtl_name: &str,
    snow: f32,
    snow_weight: f32,
) -> String {
    let mut out = String::with_capacity(mesh.vertex_count() * 64);
    let _ = writeln!(out, "# Grove tree export");
    let _ = writeln!(out, "# units: meters, Y up");
    if snow_weight.is_finite() && snow_weight > 1e-6 {
        let _ = writeln!(out, "# grove_snow_weight {snow_weight:.5}");
        let _ = writeln!(out, "# grove_snow {snow:.5}");
    }
    let _ = writeln!(out, "mtllib {mtl_name}");

    let mut offset = 0u32;
    // Write vertex colours for every mesh in the file when any mesh carries a
    // tint. OBJ readers that keep `v x y z r g b` expect the same count of
    // colour values as position values across the whole file.
    let snow_on = snow.is_finite() && snow > 0.0;
    let with_colors = snow_on
        || [&mesh.bark, &mesh.roots, &mesh.leaves]
            .iter()
            .any(|data| mesh_has_tint(data));
    for (object, material, data) in [
        ("Bark", "Bark", &mesh.bark),
        ("Roots", "Bark", &mesh.roots),
        ("Leaves", "Leaves", &mesh.leaves),
    ] {
        if data.is_empty() {
            continue;
        }
        write_mesh(&mut out, object, material, data, offset, 0.0, with_colors);
        offset += data.vertex_count() as u32;
    }
    // Snow crust: its own geometry with real thickness on top of branches and
    // leaf clusters, written under the Snow material with vertex colours
    // (bright top, blue flanks).
    if snow_on {
        let thickness = (mesh.bounds.size().y * 0.011).clamp(0.02, 0.09);
        for (object, data, seed) in [
            ("SnowBark", &mesh.bark, 11u64),
            ("SnowLeaves", &mesh.leaves, 23u64),
        ] {
            if data.is_empty() {
                continue;
            }
            let crust = crate::export::snow::build_snow_crust(data, snow, thickness, seed);
            if crust.is_empty() {
                continue;
            }
            write_snow_mesh(&mut out, object, &crust, offset, with_colors);
            offset += crust.vertex_count() as u32;
        }
    }
    if let Some(props) = props {
        for (object, data) in [("GroundGrass", &props.grass), ("GroundRocks", &props.rocks)] {
            if data.is_empty() {
                continue;
            }
            write_prop_mesh(&mut out, object, data, offset, with_colors);
            offset += data.vertex_count() as u32;
        }
    }
    out
}

/// Write the snow crust as its own OBJ object under the Snow material. The
/// crust carries its own vertex colours: white on the top, blue on the flanks.
fn write_snow_mesh(
    out: &mut String,
    object: &str,
    data: &MeshData,
    offset: u32,
    with_colors: bool,
) {
    let _ = writeln!(out, "o {object}");
    for (index, p) in data.positions.iter().enumerate() {
        if with_colors {
            let c = data.colors.get(index).copied().unwrap_or([1.0, 1.0, 1.0]);
            let _ = writeln!(
                out,
                "v {:.6} {:.6} {:.6} {:.6} {:.6} {:.6}",
                p[0], p[1], p[2], c[0], c[1], c[2]
            );
        } else {
            let _ = writeln!(out, "v {:.6} {:.6} {:.6}", p[0], p[1], p[2]);
        }
    }
    for uv in &data.uvs {
        let _ = writeln!(out, "vt {:.6} {:.6}", uv[0], 1.0 - uv[1]);
    }
    for n in &data.normals {
        let _ = writeln!(out, "vn {:.6} {:.6} {:.6}", n[0], n[1], n[2]);
    }
    let _ = writeln!(out, "usemtl Snow");
    let _ = writeln!(out, "s 1");
    for tri in data.indices.chunks_exact(3) {
        let a = tri[0] + offset + 1;
        let b = tri[1] + offset + 1;
        let c = tri[2] + offset + 1;
        let _ = writeln!(out, "f {a}/{a}/{a} {b}/{b}/{b} {c}/{c}/{c}");
    }
}

/// Write one prop object. Positions carry the sRGB vertex colour (`v x y z r
/// g b`), which Blender and other OBJ readers keep as a colour layer.
fn write_prop_mesh(
    out: &mut String,
    object: &str,
    data: &MeshData,
    offset: u32,
    with_colors: bool,
) {
    let _ = writeln!(out, "o {object}");
    for (index, p) in data.positions.iter().enumerate() {
        if with_colors {
            let c = crate::tree::bake::vertex_colour(data, index);
            let _ = writeln!(
                out,
                "v {:.6} {:.6} {:.6} {:.6} {:.6} {:.6}",
                p[0], p[1], p[2], c[0], c[1], c[2]
            );
        } else {
            let _ = writeln!(out, "v {:.6} {:.6} {:.6}", p[0], p[1], p[2]);
        }
    }
    for uv in &data.uvs {
        let _ = writeln!(out, "vt {:.6} {:.6}", uv[0], 1.0 - uv[1]);
    }
    for n in &data.normals {
        let _ = writeln!(out, "vn {:.6} {:.6} {:.6}", n[0], n[1], n[2]);
    }
    let _ = writeln!(out, "usemtl {object}");
    let _ = writeln!(out, "s 1");
    let has_uv = !data.uvs.is_empty();
    for tri in data.indices.chunks_exact(3) {
        let a = tri[0] + offset + 1;
        let b = tri[1] + offset + 1;
        let c = tri[2] + offset + 1;
        if has_uv {
            let _ = writeln!(out, "f {a}/{a}/{a} {b}/{b}/{b} {c}/{c}/{c}");
        } else {
            let _ = writeln!(out, "f {a}//{a} {b}//{b} {c}//{c}");
        }
    }
}

/// True when any vertex of the mesh carries a colour other than white.
pub(crate) fn mesh_has_tint(data: &MeshData) -> bool {
    crate::tree::bake::mesh_has_vertex_shading(data)
}

fn write_mesh(
    out: &mut String,
    object: &str,
    material: &str,
    data: &MeshData,
    offset: u32,
    snow: f32,
    with_colors: bool,
) {
    let _ = writeln!(out, "o {object}");
    // Leaf and petal cards carry their tint in vertex colours (`v x y z r g
    // b`), so an OBJ reader that keeps them shows the petal colours on the
    // main leaf material without a separate material per petal.
    for (index, p) in data.positions.iter().enumerate() {
        if with_colors {
            let c = data.colors.get(index).copied().unwrap_or([1.0, 1.0, 1.0]);
            let _ = writeln!(
                out,
                "v {:.6} {:.6} {:.6} {:.6} {:.6} {:.6}",
                p[0], p[1], p[2], c[0], c[1], c[2]
            );
        } else {
            let _ = writeln!(out, "v {:.6} {:.6} {:.6}", p[0], p[1], p[2]);
        }
    }
    for uv in &data.uvs {
        // OBJ texture coordinates start at the lower left; Grove stores v from
        // the top, so flip it here.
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
}

pub fn mtl_text(materials: &Materials, bark_map: Option<&str>, leaf_map: Option<&str>) -> String {
    mtl_text_with_snow(materials, bark_map, leaf_map, materials.effective_snow())
}

/// Write the shader export report of one target into the MTL as comments, so
/// a dropped node is never silent.
fn write_shader_comments(
    out: &mut String,
    materials: &Materials,
    target: crate::tree::shader::ShaderTarget,
) {
    let Some(report) = materials.shader_report(target) else {
        return;
    };
    let name = target.id();
    let _ = writeln!(
        out,
        "# grove_shader {name} exportable {}",
        report.exportable
    );
    let _ = writeln!(
        out,
        "# grove_shader {name} roughness {:.5}",
        report.roughness
    );
    let _ = writeln!(
        out,
        "# grove_shader {name} translucency {:.5}",
        report.translucency
    );
    for drop in &report.dropped {
        let _ = writeln!(
            out,
            "# grove_shader {name} dropped {} ({}): {}",
            drop.node, drop.label, drop.reason
        );
    }
}

/// The MTL text with an explicit snow amount. The forest OBJ writer takes the
/// largest snow amount of its species here, because the scene's materials are
/// only the fallback for entries without a species.
pub fn mtl_text_with_snow(
    materials: &Materials,
    bark_map: Option<&str>,
    leaf_map: Option<&str>,
    snow: f32,
) -> String {
    mtl_text_with_normals(materials, bark_map, leaf_map, snow, None, None)
}

/// The MTL text with optional baked tangent-space normal maps, referenced by
/// the Bark and Leaves materials with `norm`.
pub fn mtl_text_with_normals(
    materials: &Materials,
    bark_map: Option<&str>,
    leaf_map: Option<&str>,
    snow: f32,
    bark_normal: Option<&str>,
    leaf_normal: Option<&str>,
) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "# Grove material library");
    let snow = if materials.shaders.snow.is_some() {
        materials.effective_snow()
    } else {
        snow
    };
    let bark_report = materials.shader_report(crate::tree::shader::ShaderTarget::Bark);
    let leaf_report = materials.shader_report(crate::tree::shader::ShaderTarget::Leaf);
    let snow_report = materials.shader_report(crate::tree::shader::ShaderTarget::Snow);

    let _ = writeln!(out, "newmtl Bark");
    write_color(
        &mut out,
        bark_report
            .as_ref()
            .map(|report| report.base_color)
            .unwrap_or_else(|| materials.tinted_bark()),
    );
    if materials.has_advanced_response() {
        let _ = writeln!(
            out,
            "# grove_bark_bump {:.5}",
            materials.bark_bump.clamp(0.0, 1.0)
        );
        let _ = writeln!(
            out,
            "# grove_bark_wetness {:.5}",
            materials.bark_wetness.clamp(0.0, 1.0)
        );
        let _ = writeln!(
            out,
            "# grove_material_variation {:.5}",
            materials.material_variation.clamp(0.0, 1.0)
        );
        let _ = writeln!(out, "# grove_material_seed {}", materials.material_seed);
    }
    write_shader_comments(&mut out, materials, crate::tree::shader::ShaderTarget::Bark);
    let _ = writeln!(out, "Ka 0.0 0.0 0.0");
    let _ = writeln!(out, "Ks 0.05 0.05 0.05");
    let bark_ns = bark_report
        .as_ref()
        .map(|report| ((1.0 - report.roughness.clamp(0.0, 1.0)) * 1000.0).max(1.0))
        .unwrap_or(16.0);
    let _ = writeln!(out, "Ns {bark_ns:.1}");
    let _ = writeln!(out, "d 1.0");
    let _ = writeln!(out, "illum 2");
    if let Some(map) = bark_map {
        let _ = writeln!(
            out,
            "map_Kd -s {:.3} {:.3} 1 {map}",
            materials.bark_tiling, materials.bark_tiling
        );
    }
    if let Some(normal) = bark_normal {
        let _ = writeln!(out, "norm {normal}");
        let _ = writeln!(out, "# grove_normal_map {normal}");
    }

    let _ = writeln!(out, "newmtl Leaves");
    write_color(
        &mut out,
        leaf_report
            .as_ref()
            .map(|report| report.base_color)
            .unwrap_or_else(|| materials.tinted_leaves()),
    );
    if materials.has_advanced_response() || leaf_report.is_some() {
        let translucency = leaf_report
            .as_ref()
            .map(|report| report.translucency)
            .unwrap_or_else(|| materials.leaf_translucency.clamp(0.0, 1.0));
        let _ = writeln!(out, "# grove_leaf_translucency {translucency:.5}");
        let _ = writeln!(
            out,
            "# grove_subsurface {:.5}",
            materials.subsurface.clamp(0.0, 1.0)
        );
        let _ = writeln!(
            out,
            "# grove_material_variation {:.5}",
            materials.material_variation.clamp(0.0, 1.0)
        );
        let _ = writeln!(out, "# grove_material_seed {}", materials.material_seed);
    }
    write_shader_comments(&mut out, materials, crate::tree::shader::ShaderTarget::Leaf);
    let _ = writeln!(out, "Ka 0.0 0.0 0.0");
    let _ = writeln!(out, "Ks 0.05 0.05 0.05");
    let leaf_ns = leaf_report
        .as_ref()
        .map(|report| ((1.0 - report.roughness.clamp(0.0, 1.0)) * 1000.0).max(1.0))
        .unwrap_or(16.0);
    let _ = writeln!(out, "Ns {leaf_ns:.1}");
    let _ = writeln!(out, "d 1.0");
    let _ = writeln!(out, "illum 2");
    if let Some(map) = leaf_map {
        let _ = writeln!(
            out,
            "map_Kd -s {:.3} {:.3} 1 {map}",
            materials.leaf_tiling, materials.leaf_tiling
        );
        // Alpha mask for leaf sprites; loaders that ignore it still get map_Kd.
        let _ = writeln!(out, "map_d {map}");
    }
    if let Some(normal) = leaf_normal {
        let _ = writeln!(out, "norm {normal}");
        let _ = writeln!(out, "# grove_normal_map {normal}");
    }

    if snow.is_finite() && snow > 0.0 {
        let colour = snow_report
            .as_ref()
            .map(|report| report.base_color)
            .unwrap_or_else(crate::export::snow::snow_srgb);
        let _ = writeln!(out, "newmtl Snow");
        write_color(&mut out, colour);
        write_shader_comments(&mut out, materials, crate::tree::shader::ShaderTarget::Snow);
        let _ = writeln!(out, "Ka 0.0 0.0 0.0");
        let _ = writeln!(out, "Ks 0.05 0.05 0.05");
        let snow_ns = snow_report
            .as_ref()
            .map(|report| ((1.0 - report.roughness.clamp(0.0, 1.0)) * 1000.0).max(1.0))
            .unwrap_or(16.0);
        let _ = writeln!(out, "Ns {snow_ns:.1}");
        let _ = writeln!(out, "d 1.0");
        let _ = writeln!(out, "illum 2");
    }
    out
}

fn write_color(out: &mut String, color: [f32; 3]) {
    let _ = writeln!(
        out,
        "Kd {:.5} {:.5} {:.5}",
        color[0].clamp(0.0, 1.0),
        color[1].clamp(0.0, 1.0),
        color[2].clamp(0.0, 1.0)
    );
}
