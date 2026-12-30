//! Browser exports: build the same files with the app's writers, then hand
//! them to the browser as downloads.

use crate::billboard::Billboard;
use crate::export;
use crate::export::job::{ExportInput, ExportKind};
use crate::export::lods::{LOD_MANIFEST_VERSION, LodEntry, LodManifest};
use crate::mesh::TreeMesh;
use crate::model::Materials;
use image::RgbaImage;
use std::io::Cursor;

/// Encode an image as PNG bytes.
fn png_bytes(image: &RgbaImage) -> Result<Vec<u8>, String> {
    let mut cursor = Cursor::new(Vec::new());
    image
        .write_to(&mut cursor, image::ImageFormat::Png)
        .map_err(|e| format!("Cannot encode PNG: {e}"))?;
    Ok(cursor.into_inner())
}

fn download(name: &str, mime: &str, bytes: &[u8]) -> Result<(), String> {
    crate::web::download(name, mime, bytes)
}

/// Download the baked bark and leaf normal maps next to a browser export and
/// return their file names.
fn download_normal_maps(
    name: &str,
    materials: &Materials,
    files: &mut Vec<String>,
) -> Result<Vec<String>, String> {
    let settings = materials.bakes.clamped();
    if !settings.normal_map {
        return Ok(Vec::new());
    }
    let (bark_name, leaf_name) = crate::tree::bake::normal_file_names(name);
    let bark = crate::tree::bake::bark_normal_map(materials, settings.resolution);
    let leaf = crate::tree::bake::leaf_normal_map(materials, settings.resolution);
    download(&bark_name, "image/png", &png_bytes(&bark)?)?;
    download(&leaf_name, "image/png", &png_bytes(&leaf)?)?;
    files.push(bark_name.clone());
    files.push(leaf_name.clone());
    Ok(vec![bark_name, leaf_name])
}

/// Download `<name>.obj`, its `.mtl` and the textures it names. Returns the
/// list of downloaded files.
pub fn export_obj(name: &str, tree: &TreeMesh, materials: &Materials) -> Result<String, String> {
    export_obj_scene(name, tree, None, materials)
}

/// The same, with the ground props of the single-tree scene when they are on.
pub fn export_obj_scene(
    name: &str,
    tree: &TreeMesh,
    props: Option<&crate::tree::props::GroundPropsMesh>,
    materials: &Materials,
) -> Result<String, String> {
    let props = props.filter(|props| !props.is_empty());
    let mtl_name = format!("{name}.mtl");
    let mut files: Vec<String> = Vec::new();

    let bark_map = if materials.bark_texture.trim().is_empty() {
        None
    } else {
        let bytes = crate::assets::read_bytes(materials.bark_texture.trim())?;
        let extension = std::path::Path::new(materials.bark_texture.trim())
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_ascii_lowercase())
            .unwrap_or_else(|| "png".to_owned());
        let extension = if extension == "jpeg" {
            "jpg"
        } else {
            &extension
        };
        let file = format!("{name}_bark.{extension}");
        let mime = if extension == "jpg" {
            "image/jpeg"
        } else {
            "image/png"
        };
        download(&file, mime, &bytes)?;
        files.push(file.clone());
        Some(file)
    };

    let leaf_map = if materials.leaf_texture.trim().is_empty() {
        None
    } else {
        let atlas = crate::tree::leaf_atlas::LeafAtlas::from_path(materials.leaf_texture.trim())?;
        let file = format!("{name}_leaves.png");
        download(&file, "image/png", &png_bytes(&atlas.image)?)?;
        files.push(file.clone());
        Some(file)
    };

    let mut baked_tree = tree.clone();
    crate::tree::generator::bake_tree(&mut baked_tree, &materials.clone());
    let obj = export::obj::obj_text_scene_with_snow(&baked_tree, props, &mtl_name, materials.snow);
    download(&format!("{name}.obj"), "text/plain", obj.as_bytes())?;
    files.push(format!("{name}.obj"));
    let normal_files = download_normal_maps(name, materials, &mut files)?;
    let mut mtl = export::obj::mtl_text_with_normals(
        materials,
        bark_map.as_deref(),
        leaf_map.as_deref(),
        materials.snow,
        normal_files.first().map(String::as_str),
        normal_files.get(1).map(String::as_str),
    );
    if let Some(props) = props {
        if !props.grass.is_empty() {
            export::obj::push_prop_mtl(&mut mtl, "GroundGrass", [0.31, 0.48, 0.14], 0.7);
        }
        if !props.rocks.is_empty() {
            export::obj::push_prop_mtl(&mut mtl, "GroundRocks", [0.56, 0.54, 0.50], 0.86);
        }
    }
    download(&mtl_name, "text/plain", mtl.as_bytes())?;
    files.push(mtl_name);
    Ok(files.join(", "))
}

/// Download one glTF file (`<name>.glb` or `<name>.gltf` plus `.bin`).
pub fn export_gltf(
    name: &str,
    extension: &str,
    tree: &TreeMesh,
    materials: &Materials,
) -> Result<String, String> {
    export_gltf_with(
        name,
        extension,
        tree,
        materials,
        &crate::model::Wind::default(),
        &Default::default(),
        0,
        &Default::default(),
        &Default::default(),
    )
}

/// The same, with the optional wind and growth bakes.
pub fn export_gltf_with(
    name: &str,
    extension: &str,
    tree: &TreeMesh,
    materials: &Materials,
    wind: &crate::model::Wind,
    bake: &crate::export::wind_bake::WindBake,
    seed: u64,
    growth_bake: &crate::export::growth_bake::GrowthBake,
    growth_age: &crate::export::growth_bake::GrowthAge,
) -> Result<String, String> {
    export_gltf_scene_with(
        name,
        extension,
        tree,
        None,
        materials,
        wind,
        bake,
        seed,
        growth_bake,
        growth_age,
    )
}

/// The same, with the ground props of the single-tree scene when they are on.
#[allow(clippy::too_many_arguments)]
pub fn export_gltf_scene_with(
    name: &str,
    extension: &str,
    tree: &TreeMesh,
    props: Option<&crate::tree::props::GroundPropsMesh>,
    materials: &Materials,
    wind: &crate::model::Wind,
    bake: &crate::export::wind_bake::WindBake,
    seed: u64,
    growth_bake: &crate::export::growth_bake::GrowthBake,
    growth_age: &crate::export::growth_bake::GrowthAge,
) -> Result<String, String> {
    let mut already = Vec::new();
    let normals = download_normal_maps(name, materials, &mut already)?;
    let normal_note = if normals.is_empty() {
        String::new()
    } else {
        format!(", {}", normals.join(", "))
    };
    let (document, bin) = if extension.eq_ignore_ascii_case("gltf") {
        let bin_name = format!("{name}.bin");
        let (document, bin) = export::gltf::build_gltf_scene_with_animations_and_age(
            tree,
            props,
            materials,
            Some(&bin_name),
            "LOD0",
            wind,
            bake,
            seed,
            growth_bake,
            growth_age,
        )?;
        let text = serde_json::to_string_pretty(&document)
            .map_err(|e| format!("Cannot write glTF JSON: {e}"))?;
        download(&format!("{name}.gltf"), "model/gltf+json", text.as_bytes())?;
        download(&bin_name, "application/octet-stream", &bin)?;
        return Ok(format!("{name}.gltf, {bin_name}{normal_note}"));
    } else {
        export::gltf::build_gltf_scene_with_animations_and_age(
            tree,
            props,
            materials,
            None,
            "LOD0",
            wind,
            bake,
            seed,
            growth_bake,
            growth_age,
        )?
    };
    if extension.eq_ignore_ascii_case("gltf") {
        return Ok(format!("{name}.gltf"));
    }
    let bytes = export::gltf::to_glb(&document, &bin)?;
    let file = format!("{name}.glb");
    download(&file, "model/gltf-binary", &bytes)?;
    Ok(format!("{file}{normal_note}"))
}

fn bake_billboard(input: &ExportInput) -> Result<Billboard, String> {
    match &input.billboard {
        Some(billboard) => Ok(billboard.clone()),
        None => crate::billboard::bake_with_settings(
            &input.tree,
            &input.materials,
            input.billboard_planes.clamp(1, 3),
            crate::billboard::BillboardSettings {
                views: input.billboard_views,
                atlas_size: input.billboard_atlas_size,
            },
        ),
    }
}

fn downloaded(label: &str, files: &[String]) -> String {
    format!("{label}: downloaded {}.", files.join(", "))
}

fn run_kind(kind: ExportKind, input: &ExportInput) -> Result<String, String> {
    let name = &input.name;
    let single_materials = match &input.forest {
        Some(forest) => crate::tree::season::seasonal_materials(
            &input.materials,
            forest.season,
            forest.season_amount,
        ),
        None => input.materials.clone(),
    };
    // The single-tree rows bake AO and normal maps exactly as the desktop job
    // does, so the browser download carries the same vertex colours.
    let mut baked_tree = input.tree.clone();
    crate::tree::generator::bake_tree(&mut baked_tree, &single_materials);
    match kind {
        ExportKind::Obj => {
            if let Some(forest) = &input.forest {
                let trees =
                    crate::tree::forest::ForestScene::build_export_at_with_variation_and_materials(
                        &input.params,
                        &input.materials,
                        forest,
                        &input.forest_variation,
                        input.growth,
                        input.forest_lod as usize,
                    );
                let mtl_name = "forest.mtl";
                let text = export::forest::forest_obj_text(&trees.trees, mtl_name);
                let snow = trees
                    .trees
                    .iter()
                    .map(|tree| tree.materials.snow)
                    .fold(input.materials.snow, f32::max);
                let mtl = export::obj::mtl_text_with_snow(&input.materials, None, None, snow);
                let json = export::forest::forest_json_text_with(forest, &trees.trees)?;
                download("forest.obj", "text/plain", text.as_bytes())?;
                download(mtl_name, "text/plain", mtl.as_bytes())?;
                download("forest.json", "application/json", json.as_bytes())?;
                return Ok(downloaded(
                    "OBJ",
                    &[
                        "forest.obj".to_owned(),
                        mtl_name.to_owned(),
                        "forest.json".to_owned(),
                    ],
                ));
            }
            let props =
                crate::tree::props::scene_props(&input.ground_props, &input.params, &baked_tree);
            let files = export_obj_scene(name, &baked_tree, props.as_ref(), &single_materials)?;
            Ok(format!("OBJ: downloaded {files}."))
        }
        ExportKind::Gltf => {
            if let Some(forest) = &input.forest {
                // Wind bake is dropped for forests by `bake_drop_lines`; the
                // growth clip is baked by the forest exporter below.
                let trees =
                    crate::tree::forest::ForestScene::build_export_at_with_variation_and_materials(
                        &input.params,
                        &input.materials,
                        forest,
                        &input.forest_variation,
                        input.growth,
                        input.forest_lod as usize,
                    );
                let ground = crate::tree::ground::layer(forest);
                let growth = Some((&input.growth_bake, &input.growth_age, input.params.seed));
                let (document, bin) = if input.forest_shared {
                    export::forest::build_forest_gltf_shared_with_ground_and_growth(
                        &trees.trees,
                        &input.materials,
                        Some(&ground),
                        growth,
                    )?
                } else {
                    export::forest::build_forest_gltf_with_ground_and_growth(
                        &trees.trees,
                        &input.materials,
                        Some(&ground),
                        growth,
                    )?
                };
                let bytes = export::gltf::to_glb(&document, &bin)?;
                let json = export::forest::forest_json_text_with(forest, &trees.trees)?;
                download("forest.glb", "model/gltf-binary", &bytes)?;
                download("forest.json", "application/json", json.as_bytes())?;
                return Ok(downloaded(
                    "glTF",
                    &["forest.glb".to_owned(), "forest.json".to_owned()],
                ));
            }
            let props =
                crate::tree::props::scene_props(&input.ground_props, &input.params, &baked_tree);
            let file = export_gltf_scene_with(
                name,
                "glb",
                &baked_tree,
                props.as_ref(),
                &input.materials,
                &input.wind,
                &input.wind_bake,
                input.params.seed,
                &input.growth_bake,
                &input.growth_age,
            )?;
            Ok(downloaded("glTF", &[file]))
        }
        ExportKind::Lods => {
            let mut files: Vec<String> = Vec::new();
            let mut entries: Vec<LodEntry> = Vec::new();
            let sizes = crate::lod::screen_sizes(input.lods.len() as u32);
            let mut lods = input.lods.clone();
            crate::tree::generator::apply_bakes(&mut lods, &single_materials);
            let mut lod0_normals: Option<(Vec<u8>, Vec<u8>)> = None;
            for (level, tree) in lods.iter().enumerate() {
                let node = format!("LOD{level}");
                let level_materials = single_materials.for_lod(level);
                let (document, bin) =
                    export::gltf::build_gltf(tree, &level_materials, None, &node)?;
                let bytes = export::gltf::to_glb(&document, &bin)?;
                let file = format!("{name}_LOD{level}.glb");
                download(&file, "model/gltf-binary", &bytes)?;
                if level_materials.bakes.clamped().normal_map {
                    let settings = level_materials.bakes.clamped();
                    let (bark_name, leaf_name) =
                        crate::tree::bake::normal_file_names(&format!("{name}_LOD{level}"));
                    let bark =
                        crate::tree::bake::bark_normal_map(&level_materials, settings.resolution);
                    let leaf =
                        crate::tree::bake::leaf_normal_map(&level_materials, settings.resolution);
                    let mut bark_bytes = png_bytes(&bark)?;
                    let mut leaf_bytes = png_bytes(&leaf)?;
                    if level == 0 {
                        lod0_normals = Some((bark_bytes.clone(), leaf_bytes.clone()));
                    } else if single_materials.material_for_lod(level).bake_source
                        == crate::tree::lod_materials::LodBakeSource::Lod0
                        && let Some((bark0, leaf0)) = &lod0_normals
                    {
                        bark_bytes = bark0.clone();
                        leaf_bytes = leaf0.clone();
                    }
                    download(&bark_name, "image/png", &bark_bytes)?;
                    download(&leaf_name, "image/png", &leaf_bytes)?;
                    files.push(bark_name);
                    files.push(leaf_name);
                }
                entries.push(LodEntry {
                    file: file.clone(),
                    triangles: tree.triangle_count(),
                    screen_size: sizes.get(level).copied().unwrap_or(0.0),
                    kind: None,
                    billboard: None,
                    materials: Some(single_materials.lod_record(level)),
                });
                files.push(file);
            }
            if let Some(billboard) = &input.billboard {
                let bytes = export::billboard::billboard_glb_bytes(billboard)?;
                let file = format!("{name}_billboard.glb");
                download(&file, "model/gltf-binary", &bytes)?;
                entries.push(LodEntry {
                    file: file.clone(),
                    triangles: billboard.triangle_count(),
                    screen_size: crate::lod::billboard_screen_size(input.lods.len() as u32),
                    kind: Some("billboard".to_owned()),
                    billboard: (billboard.views > 1).then(|| billboard.metadata()),
                    materials: Some(single_materials.lod_record(0)),
                });
                files.push(file);
            }
            let collision = format!("{name}_collision.glb");
            let hulls = export::collision::build(&input.tree, &input.params);
            let mesh = export::collision::to_mesh(&hulls);
            let (document, bin) =
                export::gltf::build_gltf(&mesh, &input.materials, None, "Collision")?;
            let bytes = export::gltf::to_glb(&document, &bin)?;
            download(&collision, "model/gltf-binary", &bytes)?;
            files.push(collision.clone());
            let manifest = LodManifest {
                version: LOD_MANIFEST_VERSION,
                lods: entries,
                collision: Some(collision),
            };
            let json = serde_json::to_string_pretty(&manifest)
                .map_err(|e| format!("Cannot write the LOD manifest: {e}"))?;
            download("lod.json", "application/json", json.as_bytes())?;
            files.push("lod.json".to_owned());
            Ok(format!(
                "LOD set: downloaded {} files ({} levels, {}-{} collision boxes, shadow {}).",
                files.len(),
                manifest.lods.len(),
                hulls.len(),
                hulls.len(),
                if input.cast_shadow { "on" } else { "off" }
            ))
        }
        ExportKind::Billboard => {
            let billboard = bake_billboard(input)?;
            let bytes = export::billboard::billboard_glb_bytes(&billboard)?;
            let file = format!("{name}_billboard.glb");
            download(&file, "model/gltf-binary", &bytes)?;
            Ok(downloaded("Billboard", &[file]))
        }
        ExportKind::Collision => {
            let hulls = export::collision::build(&input.tree, &input.params);
            let mesh = export::collision::to_mesh(&hulls);
            let (document, bin) =
                export::gltf::build_gltf(&mesh, &input.materials, None, "Collision")?;
            let bytes = export::gltf::to_glb(&document, &bin)?;
            let file = format!("{name}_collision.glb");
            download(&file, "model/gltf-binary", &bytes)?;
            Ok(format!(
                "Collision: downloaded {file} ({} tapered boxes, shadow {}).",
                hulls.len(),
                if input.cast_shadow { "on" } else { "off" }
            ))
        }
        ExportKind::WindSamples => {
            let set = crate::wind_samples::build_with(&input.wind);
            let json = crate::wind_samples::to_json(&set)?;
            download("wind_samples.json", "application/json", json.as_bytes())?;
            Ok(format!(
                "Wind samples: downloaded wind_samples.json ({} samples).",
                set.samples.len()
            ))
        }
    }
}

/// Run the export rows in the browser, all at once, and return the log lines.
pub fn run_export(input: &ExportInput, kinds: Vec<ExportKind>) -> Vec<(bool, String)> {
    let mut lines = Vec::new();
    for kind in kinds {
        let _ = &input.folder;
        lines.push((false, format!("{}: preparing…", kind.label())));
        match run_kind(kind, input) {
            Ok(note) => {
                lines.push((false, note));
                // The browser export log gets the same shader export report as
                // the desktop build, so no drop is silent there either.
                if kind != ExportKind::WindSamples {
                    for line in input.materials.shader_report_lines() {
                        lines.push((false, format!("Shader: {line}")));
                    }
                }
                // A bake that cannot run on this row is dropped with its reason
                // in the log, the same way the shader drops are reported.
                for line in crate::export::job::bake_drop_lines(kind, input) {
                    lines.push((true, format!("Bake: {line}")));
                }
            }
            Err(error) => lines.push((true, format!("{}: failed, {error}", kind.label()))),
        }
    }
    lines
}
