//! Texture atlas baker: packer rules, UV remap, baked forest files, CLI and
//! the app's clear errors.

use grove::app::{AppState, UiOptions};
use grove::export::atlas::{
    AtlasFormat, AtlasInput, AtlasOptions, AtlasTile, BakedTile, TileRequest, bake_forest_atlas,
    leaf_local_uv, pack_tiles, remap_bark_uv, remap_leaf_uv, run_atlas_bake, write_baked_forest,
};
use grove::export::export_forest_glb;
use grove::gpu;
use grove::model::{Materials, TreeParams};
use grove::species::SpeciesFile;
use grove::theme::ThemeMode;
use grove::tree::forest::{
    ForestParams, ForestScene, ForestSpecies, ForestVariation, SceneMode, species_materials,
};
use image::{Rgba, RgbaImage};
use serde_json::Value;
use std::collections::BTreeSet;
use std::path::Path;
use std::process::Command;

fn params() -> TreeParams {
    TreeParams {
        branch_count: 3,
        children_per_split: 2,
        levels: 2,
        leaf_density: 0.35,
        radial_segments: 4,
        segments_per_branch: 2,
        ..TreeParams::default()
    }
}

fn write_texture(path: &Path, size: u32, base: [u8; 4], accent: [u8; 4]) {
    let mut image = RgbaImage::from_pixel(size, size, Rgba(base));
    for y in 0..size {
        for x in 0..size {
            if (x / 4 + y / 4) % 2 == 0 {
                image.put_pixel(x, y, Rgba(accent));
            }
        }
    }
    image.save(path).expect("save the test texture");
}

fn textured_species(
    name: &str,
    bark: &Path,
    leaf: &Path,
    bark_color: [f32; 3],
    leaf_color: [f32; 3],
) -> SpeciesFile {
    let materials = Materials {
        bark_texture: bark.display().to_string(),
        leaf_texture: leaf.display().to_string(),
        bark_color,
        leaf_color,
        ..Materials::default()
    };
    SpeciesFile::from_plant(name, &params(), &materials)
}

fn uv_in_tile(uv: [f32; 2], tile: &AtlasTile, width: u32, height: u32) -> bool {
    let x = uv[0] * width as f32;
    let y = uv[1] * height as f32;
    let margin = 0.01;
    x >= tile.x as f32 - margin
        && x <= (tile.x + tile.width) as f32 + margin
        && y >= tile.y as f32 - margin
        && y <= (tile.y + tile.height) as f32 + margin
}

fn uv_in_baked_tile(uv: [f32; 2], tile: &BakedTile, width: u32, height: u32) -> bool {
    let x = uv[0] * width as f32;
    let y = uv[1] * height as f32;
    let margin = 0.01;
    x >= tile.x as f32 - margin
        && x <= (tile.x + tile.width) as f32 + margin
        && y >= tile.y as f32 - margin
        && y <= (tile.y + tile.height) as f32 + margin
}

fn grove(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_grove"))
        .args(args)
        .output()
        .expect("run grove")
}

#[test]
fn the_packer_keeps_every_tile_inside_with_padding_and_no_overlaps() {
    let requests = vec![
        TileRequest {
            key: "bark|a".to_owned(),
            width: 128,
            height: 128,
        },
        TileRequest {
            key: "bark|b".to_owned(),
            width: 256,
            height: 128,
        },
        TileRequest {
            key: "leaf|a".to_owned(),
            width: 64,
            height: 64,
        },
        TileRequest {
            key: "leaf|b".to_owned(),
            width: 48,
            height: 96,
        },
        TileRequest {
            key: "leaf|c".to_owned(),
            width: 32,
            height: 32,
        },
    ];
    for padding in [0u32, 4, 8, 16] {
        let layout = pack_tiles(&requests, padding, 1024).expect("pack the tiles");
        assert!(
            layout.width.is_power_of_two() && layout.height.is_power_of_two(),
            "padding {padding}: the atlas {0}×{1} is not power of two",
            layout.width,
            layout.height
        );
        assert!(layout.width <= 1024 && layout.height <= 1024);
        assert_eq!(layout.tiles.len(), requests.len());

        for (tile, request) in layout.tiles.iter().zip(&requests) {
            assert_eq!(tile.key, request.key, "the tile order follows the requests");
            assert_eq!((tile.width, tile.height), (request.width, request.height));
            assert_eq!(tile.padding, padding);
            // The content and its padding ring stay inside the atlas.
            assert!(tile.x >= padding, "{tile:?} is too close to the left edge");
            assert!(tile.y >= padding, "{tile:?} is too close to the top edge");
            assert!(
                tile.x + tile.width + padding <= layout.width,
                "{tile:?} leaves the right edge"
            );
            assert!(
                tile.y + tile.height + padding <= layout.height,
                "{tile:?} leaves the bottom edge"
            );
            let [px, py, pw, ph] = tile.padded();
            assert!(px + pw <= layout.width && py + ph <= layout.height);
            assert!(tile.contains_uv(
                [
                    (tile.x + tile.width / 2) as f32 / layout.width as f32,
                    (tile.y + tile.height / 2) as f32 / layout.height as f32,
                ],
                layout.width,
                layout.height
            ));
        }

        for (index, a) in layout.tiles.iter().enumerate() {
            for b in layout.tiles.iter().skip(index + 1) {
                // Content rectangles do not overlap.
                let overlap = a.x < b.x + b.width
                    && b.x < a.x + a.width
                    && a.y < b.y + b.height
                    && b.y < a.y + a.height;
                assert!(!overlap, "padding {padding}: {a:?} overlaps {b:?}");
                // The padding is kept: the content boxes keep at least
                // 2 * padding pixels apart along one axis.
                let gap = 2 * padding;
                let apart = a.x + a.width + gap <= b.x
                    || b.x + b.width + gap <= a.x
                    || a.y + a.height + gap <= b.y
                    || b.y + b.height + gap <= a.y;
                assert!(
                    apart,
                    "padding {padding}: less than {gap} px between {a:?} and {b:?}"
                );
            }
        }
    }
}

#[test]
fn the_packer_is_deterministic_and_reports_a_full_atlas() {
    let requests = vec![
        TileRequest {
            key: "bark|oak".to_owned(),
            width: 64,
            height: 64,
        },
        TileRequest {
            key: "leaf|oak".to_owned(),
            width: 32,
            height: 32,
        },
        TileRequest {
            key: "leaf|palm".to_owned(),
            width: 48,
            height: 48,
        },
    ];
    let first = pack_tiles(&requests, 8, 512).expect("pack");
    let second = pack_tiles(&requests, 8, 512).expect("pack again");
    assert_eq!(first, second, "same requests give the same layout");

    let empty = pack_tiles(&[], 8, 512).unwrap_err();
    assert!(empty.contains("no textures"), "{empty}");

    let too_big = pack_tiles(
        &[TileRequest {
            key: "bark|huge".to_owned(),
            width: 100,
            height: 100,
        }],
        8,
        64,
    )
    .unwrap_err();
    assert!(too_big.contains("larger than"), "{too_big}");

    let many: Vec<TileRequest> = (0..30)
        .map(|index| TileRequest {
            key: format!("tile {index}"),
            width: 64,
            height: 64,
        })
        .collect();
    let full = pack_tiles(&many, 8, 256).unwrap_err();
    assert!(full.contains("more than a 256×256 atlas"), "{full}");
}

#[test]
fn uv_remap_puts_every_vertex_inside_its_tile_content() {
    let tile = AtlasTile {
        key: "bark".to_owned(),
        x: 16,
        y: 32,
        width: 64,
        height: 32,
        padding: 8,
    };
    let (atlas_width, atlas_height) = (256u32, 128u32);
    let materials = Materials {
        bark_tiling: 1.0,
        ..Materials::default()
    };
    for (uv, expected) in [
        ([0.0, 0.0], [16.0, 32.0]),
        ([0.75, 0.25], [64.0, 40.0]),
        ([0.25, 0.5], [32.0, 48.0]),
        ([1.25, -0.5], [32.0, 48.0]),
        // A whole number wraps to the tile origin, as the tiling shader does.
        ([1.0, 1.0], [16.0, 32.0]),
    ] {
        let mapped = remap_bark_uv(uv, &materials, &tile, atlas_width, atlas_height);
        let px = mapped[0] * atlas_width as f32;
        let py = mapped[1] * atlas_height as f32;
        assert!(
            (px - expected[0]).abs() < 1e-3 && (py - expected[1]).abs() < 1e-3,
            "{uv:?} mapped to ({px}, {py}), expected {expected:?}"
        );
        assert!(uv_in_tile(mapped, &tile, atlas_width, atlas_height));
    }

    // Tiling wraps inside the tile content, so the UV never leaves the tile.
    let tiled = Materials {
        bark_tiling: 2.0,
        ..Materials::default()
    };
    let wrapped = remap_bark_uv([0.625, 0.25], &tiled, &tile, atlas_width, atlas_height);
    assert!((wrapped[0] * atlas_width as f32 - 32.0).abs() < 1e-3);
    assert!((wrapped[1] * atlas_height as f32 - 48.0).abs() < 1e-3);
    assert!(uv_in_tile(wrapped, &tile, atlas_width, atlas_height));

    // The leaf mapping keeps each card in its 2x2 cell of the leaf atlas.
    let leaf_tile = AtlasTile {
        key: "leaf".to_owned(),
        x: 160,
        y: 40,
        width: 40,
        height: 40,
        padding: 4,
    };
    let leaf_plain = Materials::default();
    let baked = leaf_local_uv([0.625, 0.125], &leaf_plain);
    assert!((baked[0] - 0.625).abs() < 1e-5 && (baked[1] - 0.125).abs() < 1e-5);
    let mut leaf_tiled = Materials {
        leaf_tiling: 2.0,
        ..Materials::default()
    };
    let local = leaf_local_uv([0.625, 0.125], &leaf_tiled);
    assert!((local[0] - 0.75).abs() < 1e-5, "{local:?}");
    assert!((local[1] - 0.25).abs() < 1e-5, "{local:?}");
    let mapped = remap_leaf_uv([0.625, 0.125], &leaf_tiled, &leaf_tile, 256, 128);
    assert!((mapped[0] * 256.0 - (160.0 + 0.75 * 40.0)).abs() < 1e-3);
    assert!((mapped[1] * 128.0 - (40.0 + 0.25 * 40.0)).abs() < 1e-3);
    assert!(uv_in_tile(mapped, &leaf_tile, 256, 128));

    // A picked atlas cell overrides the card cell.
    leaf_tiled.leaf_tiling = 1.0;
    leaf_tiled.atlas_cell = Some(3);
    let cell = leaf_local_uv([0.2, 0.2], &leaf_tiled);
    assert!((cell[0] - 0.7).abs() < 1e-5 && (cell[1] - 0.7).abs() < 1e-5);
}

#[test]
fn a_small_forest_bakes_atlases_and_remaps_every_uv() {
    let dir = tempfile::tempdir().expect("temp dir");
    let bark_a = dir.path().join("bark_a.png");
    let bark_b = dir.path().join("bark_b.png");
    let leaf_a = dir.path().join("leaf_a.png");
    let leaf_b = dir.path().join("leaf_b.png");
    write_texture(&bark_a, 16, [190, 80, 60, 255], [120, 40, 30, 255]);
    write_texture(&bark_b, 16, [70, 90, 190, 255], [40, 50, 120, 255]);
    write_texture(&leaf_a, 16, [40, 150, 60, 255], [20, 90, 30, 255]);
    write_texture(&leaf_b, 16, [190, 160, 50, 255], [120, 100, 20, 255]);

    let plain = Materials {
        bark_color: [0.5, 0.3, 0.2],
        leaf_color: [0.2, 0.6, 0.2],
        ..Materials::default()
    };
    let flat_species = SpeciesFile::from_plant("Flat bush", &params(), &plain);
    let forest = ForestParams {
        count: 6,
        width: 30.0,
        depth: 30.0,
        spacing: 0.0,
        cluster_strength: 0.0,
        species: vec![
            ForestSpecies::from_definition(
                textured_species(
                    "Red oak",
                    &bark_a,
                    &leaf_a,
                    [0.7, 0.6, 0.5],
                    [1.0, 1.0, 1.0],
                ),
                40.0,
            ),
            ForestSpecies::from_definition(
                textured_species(
                    "Blue pine",
                    &bark_b,
                    &leaf_b,
                    [0.6, 0.65, 0.8],
                    [1.0, 0.9, 0.6],
                ),
                40.0,
            ),
            ForestSpecies::from_definition(flat_species, 20.0),
        ],
        ..ForestParams::default()
    };
    let scene = ForestScene::build_export_at_with_variation_and_materials(
        &params(),
        &Materials::default(),
        &forest,
        &ForestVariation::default(),
        1.0,
        0,
    );
    assert_eq!(scene.len(), 6);
    let original = scene.trees.clone();
    let names: BTreeSet<&str> = scene
        .trees
        .iter()
        .map(|tree| tree.species_name.as_str())
        .collect();
    assert_eq!(names.len(), 3, "all three species are in the small forest");

    let options = AtlasOptions {
        padding: 4,
        max_size: 512,
    };
    let baked = bake_forest_atlas(&scene.trees, options).expect("bake the forest");
    let bark = baked.bark.as_ref().expect("a bark atlas");
    let leaf = baked.leaf.as_ref().expect("a leaf atlas");
    assert_eq!(baked.trees.len(), scene.trees.len());
    assert_eq!(
        bark.tiles.len(),
        3,
        "two textured species and one flat tile"
    );
    assert_eq!(leaf.tiles.len(), 3);
    assert_eq!(baked.padding(), 4);
    assert!(baked.remapped_vertices > 0);
    assert!(bark.width().is_power_of_two() && bark.height().is_power_of_two());
    assert!(leaf.width().is_power_of_two() && leaf.height().is_power_of_two());
    assert_eq!(bark.image.dimensions(), (bark.width(), bark.height()));
    assert_eq!(leaf.image.dimensions(), (leaf.width(), leaf.height()));

    // Every tile carries a padding ring of repeated edge pixels, and the
    // padding never holds another tile's colour.
    for atlas in [bark, leaf] {
        for tile in &atlas.tiles {
            assert!(tile.padding >= 4);
            let image = &atlas.image;
            for offset in 1..=tile.padding {
                for y in 0..tile.height {
                    assert_eq!(
                        image.get_pixel(tile.x - offset, tile.y + y),
                        image.get_pixel(tile.x, tile.y + y),
                        "{}: left padding differs at {offset}",
                        tile.key
                    );
                    assert_eq!(
                        image.get_pixel(tile.x + tile.width - 1 + offset, tile.y + y),
                        image.get_pixel(tile.x + tile.width - 1, tile.y + y),
                        "{}: right padding differs at {offset}",
                        tile.key
                    );
                }
                for x in 0..tile.width {
                    assert_eq!(
                        image.get_pixel(tile.x + x, tile.y - offset),
                        image.get_pixel(tile.x + x, tile.y),
                        "{}: top padding differs at {offset}",
                        tile.key
                    );
                    assert_eq!(
                        image.get_pixel(tile.x + x, tile.y + tile.height - 1 + offset),
                        image.get_pixel(tile.x + x, tile.y + tile.height - 1),
                        "{}: bottom padding differs at {offset}",
                        tile.key
                    );
                }
            }
        }
    }

    // The two textured bark tiles hold different colours; the flat tile holds
    // the species colour.
    let oak_bark = bark
        .tiles
        .iter()
        .find(|tile| tile.species.iter().any(|name| name == "Red oak"))
        .expect("the red oak bark tile");
    let pine_bark = bark
        .tiles
        .iter()
        .find(|tile| tile.species.iter().any(|name| name == "Blue pine"))
        .expect("the blue pine bark tile");
    let flat_bark = bark
        .tiles
        .iter()
        .find(|tile| tile.species.iter().any(|name| name == "Flat bush"))
        .expect("the flat bush bark tile");
    assert_eq!(flat_bark.texture, "flat colour");
    assert_eq!(oak_bark.texture, bark_a.display().to_string());
    let oak_pixel = bark.image.get_pixel(oak_bark.x, oak_bark.y);
    let pine_pixel = bark.image.get_pixel(pine_bark.x, pine_bark.y);
    assert_ne!(oak_pixel, pine_pixel, "the two bark tiles differ");
    let flat_pixel = bark.image.get_pixel(flat_bark.x, flat_bark.y);
    assert!(flat_pixel[0] > flat_pixel[2], "the flat tile is brown");
    assert_eq!(flat_pixel[3], 255);
    let oak_leaf = leaf
        .tiles
        .iter()
        .find(|tile| tile.species.iter().any(|name| name == "Red oak"))
        .expect("the red oak leaf tile");
    let pine_leaf = leaf
        .tiles
        .iter()
        .find(|tile| tile.species.iter().any(|name| name == "Blue pine"))
        .expect("the blue pine leaf tile");
    assert_ne!(
        leaf.image.get_pixel(oak_leaf.x, oak_leaf.y),
        leaf.image.get_pixel(pine_leaf.x, pine_leaf.y),
        "the two leaf tiles differ"
    );

    // Every remapped UV is inside the content of the tile of its own species,
    // and the UVs really moved.
    for (tree, source) in baked.trees.iter().zip(&original) {
        let bark_tile = bark
            .tiles
            .iter()
            .find(|tile| tile.species.iter().any(|name| name == &tree.species_name))
            .expect("a bark tile for every species");
        let leaf_tile = leaf
            .tiles
            .iter()
            .find(|tile| tile.species.iter().any(|name| name == &tree.species_name))
            .expect("a leaf tile for every species");
        assert!(!tree.mesh.bark.uvs.is_empty());
        assert!(!tree.mesh.leaves.uvs.is_empty());
        for (uv, old) in tree.mesh.bark.uvs.iter().zip(&source.mesh.bark.uvs) {
            assert!(
                uv_in_baked_tile(*uv, bark_tile, bark.width(), bark.height()),
                "bark UV {uv:?} left its tile {bark_tile:?}"
            );
            assert!(
                bark.layout
                    .tile(&bark_tile.key)
                    .is_some_and(|packed| { packed.contains_uv(*uv, bark.width(), bark.height()) })
            );
            assert_ne!(uv, old, "the bark UV did not move");
        }
        for uv in &tree.mesh.leaves.uvs {
            assert!(
                uv_in_baked_tile(*uv, leaf_tile, leaf.width(), leaf.height()),
                "leaf UV {uv:?} left its tile {leaf_tile:?}"
            );
        }
        assert_eq!(tree.materials.bark_texture, "");
        assert_eq!(tree.materials.leaf_texture, "");
        assert_eq!(tree.materials.bark_color, [1.0, 1.0, 1.0]);
    }

    // The baked GLB carries one material pair and two embedded atlas images.
    let export_dir = dir.path().join("baked");
    let files = write_baked_forest(&export_dir, "forest", &baked, AtlasFormat::Glb)
        .expect("write the baked forest");
    assert!(files.model.exists());
    assert!(files.forest_json.exists());
    let document = gltf::Gltf::open(&files.model)
        .expect("the baked glb opens")
        .document;
    let material_names: Vec<&str> = document
        .materials()
        .map(|material| material.name().unwrap_or(""))
        .collect();
    assert_eq!(material_names, vec!["bark", "leaves"]);
    assert_eq!(document.images().count(), 2);
    assert_eq!(document.textures().count(), 2);
    for sampler in document.samplers() {
        assert_eq!(sampler.wrap_s(), gltf::texture::WrappingMode::ClampToEdge);
        assert_eq!(sampler.wrap_t(), gltf::texture::WrappingMode::ClampToEdge);
    }
    for material in document.materials() {
        let pbr = material.pbr_metallic_roughness();
        assert!(
            pbr.base_color_texture().is_some(),
            "{} must use an atlas texture",
            material.name().unwrap_or("")
        );
        assert_eq!(pbr.base_color_factor(), [1.0, 1.0, 1.0, 1.0]);
    }
    assert_eq!(document.meshes().count(), baked.trees.len());
    assert_eq!(document.nodes().count(), baked.trees.len());
    let used: BTreeSet<usize> = document
        .meshes()
        .flat_map(|mesh| mesh.primitives())
        .filter_map(|primitive| primitive.material().index())
        .collect();
    assert_eq!(used, BTreeSet::from([0, 1]));
    let (_, _, images) = gltf::import(&files.model).expect("the baked glb imports");
    assert_eq!(images.len(), 2);
    assert_eq!(images[0].width, bark.width());
    assert_eq!(images[0].height, bark.height());
    assert_eq!(images[1].width, leaf.width());
    assert_eq!(images[1].height, leaf.height());

    // The atlas images on disk match the atlases in memory.
    let bark_png = image::open(files.bark_atlas.as_ref().expect("bark png")).expect("bark png");
    assert_eq!(
        (bark_png.width(), bark_png.height()),
        (bark.width(), bark.height())
    );
    let leaf_png = image::open(files.leaf_atlas.as_ref().expect("leaf png")).expect("leaf png");
    assert_eq!(
        (leaf_png.width(), leaf_png.height()),
        (leaf.width(), leaf.height())
    );
    let manifest: Value =
        serde_json::from_str(&std::fs::read_to_string(&files.manifest).expect("read atlas.json"))
            .expect("atlas.json is JSON");
    assert_eq!(manifest["version"], 1);
    assert_eq!(manifest["padding"], 4);
    assert_eq!(manifest["bark"]["tile_count"], 3);
    assert_eq!(manifest["leaf"]["tile_count"], 3);
    assert_eq!(manifest["bark"]["width"], bark.width());
    assert_eq!(manifest["trees"], baked.trees.len());

    // The OBJ route uses the same two materials and the same atlas images.
    let obj_dir = dir.path().join("baked_obj");
    let obj_files = write_baked_forest(&obj_dir, "forest", &baked, AtlasFormat::Obj)
        .expect("write the baked OBJ");
    let obj_text = std::fs::read_to_string(&obj_files.model).expect("read obj");
    let obj_materials: BTreeSet<&str> = obj_text
        .lines()
        .filter_map(|line| line.strip_prefix("usemtl "))
        .collect();
    assert_eq!(obj_materials, BTreeSet::from(["bark", "leaves"]));
    let mtl = std::fs::read_to_string(obj_files.model.with_extension("mtl")).expect("read mtl");
    assert_eq!(mtl.matches("newmtl ").count(), 2);
    assert!(mtl.contains("forest_bark_atlas.png"));
    assert!(mtl.contains("forest_leaf_atlas.png"));

    // The plain forest export still writes one material pair per species.
    let plain_glb = dir.path().join("plain.glb");
    export_forest_glb(&plain_glb, &scene.trees, &Materials::default()).expect("plain forest glb");
    let plain_doc = gltf::Gltf::open(&plain_glb)
        .expect("plain glb opens")
        .document;
    assert_eq!(
        plain_doc.materials().count(),
        6,
        "three species keep three material pairs when the atlas is off"
    );
    assert_eq!(plain_doc.images().count(), 0);
}

#[test]
fn the_bake_reports_progress_and_writes_the_same_files() {
    let dir = tempfile::tempdir().expect("temp dir");
    let bark = dir.path().join("bark.png");
    let leaf = dir.path().join("leaf.png");
    write_texture(&bark, 16, [180, 120, 80, 255], [110, 70, 40, 255]);
    write_texture(&leaf, 16, [60, 150, 70, 255], [30, 90, 40, 255]);
    let forest = ForestParams {
        count: 3,
        width: 20.0,
        depth: 20.0,
        spacing: 0.0,
        cluster_strength: 0.0,
        species: vec![ForestSpecies::from_definition(
            textured_species("Atlas oak", &bark, &leaf, [0.7, 0.6, 0.5], [1.0, 1.0, 1.0]),
            100.0,
        )],
        ..ForestParams::default()
    };
    let folder = dir.path().join("out");
    let input = AtlasInput {
        folder: folder.clone(),
        stem: "forest".to_owned(),
        params: params(),
        materials: Materials::default(),
        forest,
        variation: ForestVariation::default(),
        growth: 1.0,
        level: 0,
        options: AtlasOptions {
            padding: 4,
            max_size: 512,
        },
        format: AtlasFormat::Glb,
    };
    let mut lines = Vec::new();
    let (atlas, files) = run_atlas_bake(&input, &mut |line| lines.push(line.to_owned()))
        .expect("run the atlas bake");
    assert!(!lines.is_empty(), "the bake reports progress");
    assert!(
        lines.iter().any(|line| line.contains("building")),
        "no build line in {lines:?}"
    );
    assert!(
        lines.iter().any(|line| line.contains("bark atlas is")),
        "no bark atlas line in {lines:?}"
    );
    assert!(
        lines.iter().any(|line| line.contains("leaf atlas is")),
        "no leaf atlas line in {lines:?}"
    );
    assert!(
        lines.iter().any(|line| line.contains("writing")),
        "no write line in {lines:?}"
    );
    assert!(files.model.exists());
    assert!(files.manifest.exists());
    assert!(folder.join("forest.json").exists());
    let view = grove::export::atlas::view_from(&atlas, &files);
    assert_eq!(view.trees, 3);
    assert_eq!(view.bark_tiles, 1);
    assert_eq!(view.leaf_tiles, 1);
    assert!(view.bark.is_some() && view.leaf.is_some());
    assert!(view.summary.contains("Wrote"), "{}", view.summary);
    let title = grove::export::atlas::atlas_manifest_text(&atlas, "forest").expect("manifest");
    assert!(title.contains("\"tile_count\": 1"));
}

#[test]
fn the_bake_refuses_a_forest_without_textures_or_trees() {
    let empty = bake_forest_atlas(&[], AtlasOptions::default()).unwrap_err();
    assert!(empty.contains("no tree"), "{empty}");

    let species = SpeciesFile::from_plant("Plain oak", &params(), &Materials::default());
    let forest = ForestParams {
        count: 2,
        species: vec![ForestSpecies::from_definition(species, 1.0)],
        ..ForestParams::default()
    };
    let scene = ForestScene::build_export_at_with_variation(
        &params(),
        &forest,
        &ForestVariation::default(),
        1.0,
        0,
    );
    assert!(
        !species_materials(&params(), &Materials::default(), &forest)[0]
            .1
            .bark_texture
            .contains("png")
    );
    let error = bake_forest_atlas(&scene.trees, AtlasOptions::default()).unwrap_err();
    assert!(error.contains("no bark or leaf textures"), "{error}");

    let missing = Materials {
        bark_texture: "examples/textures/grove_missing_bark.png".to_owned(),
        ..Materials::default()
    };
    let species = SpeciesFile::from_plant("Missing oak", &params(), &missing);
    let forest = ForestParams {
        count: 2,
        species: vec![ForestSpecies::from_definition(species, 1.0)],
        ..ForestParams::default()
    };
    let scene = ForestScene::build_export_at_with_variation(
        &params(),
        &forest,
        &ForestVariation::default(),
        1.0,
        0,
    );
    let error = bake_forest_atlas(&scene.trees, AtlasOptions::default()).unwrap_err();
    assert!(error.contains("grove_missing_bark.png"), "{error}");
    assert!(error.contains("Cannot read"), "{error}");
}

#[test]
fn the_cli_bakes_an_atlas_and_keeps_the_plain_export() {
    let dir = tempfile::tempdir().expect("temp dir");
    let bark = dir.path().join("bark.png");
    let leaf = dir.path().join("leaf.png");
    write_texture(&bark, 16, [180, 120, 80, 255], [110, 70, 40, 255]);
    write_texture(&leaf, 16, [60, 150, 70, 255], [30, 90, 40, 255]);
    let species_a = dir.path().join("atlas_oak.species.json");
    let species_b = dir.path().join("atlas_pine.species.json");
    let file_a = textured_species("Atlas oak", &bark, &leaf, [0.7, 0.6, 0.5], [1.0, 1.0, 1.0]);
    let file_b = textured_species(
        "Atlas pine",
        &bark,
        &leaf,
        [0.5, 0.55, 0.6],
        [0.8, 0.9, 0.7],
    );
    std::fs::write(&species_a, file_a.to_json().expect("species json")).expect("write species");
    std::fs::write(&species_b, file_b.to_json().expect("species json")).expect("write species");

    let mut scene = grove::agent::new_scene("oak", Some(5)).expect("oak scene");
    scene.mode = SceneMode::Forest;
    scene.forest.count = 3;
    scene.forest.width = 24.0;
    scene.forest.depth = 24.0;
    scene.forest.spacing = 0.0;
    scene.forest.cluster_strength = 0.0;
    scene.forest.species = vec![
        ForestSpecies::from_file(species_a.to_str().expect("path"), 60.0),
        ForestSpecies::from_file(species_b.to_str().expect("path"), 40.0),
    ];
    let scene_path = dir.path().join("forest_scene.json");
    grove::scene::save_scene(&scene_path, &scene).expect("save scene");
    let scene_arg = scene_path.to_str().expect("scene path");

    let atlas_dir = dir.path().join("atlas_out");
    let output = grove(&[
        "atlas",
        scene_arg,
        "--out",
        atlas_dir.to_str().expect("atlas folder"),
        "--atlas-padding",
        "4",
    ]);
    assert!(
        output.status.success(),
        "atlas failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("Atlas baked"), "{stdout}");
    assert!(stdout.contains("forest.glb"), "{stdout}");
    for name in [
        "forest.glb",
        "forest_bark_atlas.png",
        "forest_leaf_atlas.png",
        "atlas.json",
        "forest.json",
    ] {
        assert!(atlas_dir.join(name).exists(), "{name} is missing");
    }
    let document = gltf::Gltf::open(atlas_dir.join("forest.glb"))
        .expect("atlas glb opens")
        .document;
    assert_eq!(document.materials().count(), 2);
    assert_eq!(document.images().count(), 2);

    // The existing export route takes --atlas on and writes the same pair.
    let export_dir = dir.path().join("export_out");
    let export_model = export_dir.join("grove_forest.glb");
    let output = grove(&[
        "export",
        scene_arg,
        "--format",
        "glb",
        "--out",
        export_model.to_str().expect("export path"),
        "--atlas",
        "on",
        "--atlas-padding",
        "4",
    ]);
    assert!(
        output.status.success(),
        "atlas export failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(export_model.exists());
    assert!(export_dir.join("grove_forest_bark_atlas.png").exists());
    assert!(export_dir.join("grove_forest_leaf_atlas.png").exists());
    let document = gltf::Gltf::open(&export_model)
        .expect("baked export glb opens")
        .document;
    assert_eq!(document.materials().count(), 2);

    // Without --atlas on, the forest export still writes one pair per species.
    let plain_model = dir.path().join("plain_forest.glb");
    let output = grove(&[
        "export",
        scene_arg,
        "--format",
        "glb",
        "--out",
        plain_model.to_str().expect("plain path"),
    ]);
    assert!(output.status.success());
    let plain_doc = gltf::Gltf::open(&plain_model)
        .expect("plain glb opens")
        .document;
    assert_eq!(plain_doc.materials().count(), 4);

    // A forest with no textures gives a clear error.
    let plain_dir = dir.path().join("plain_out");
    let output = grove(&[
        "atlas",
        "--preset",
        "oak",
        "--forest",
        "--forest-count",
        "3",
        "--out",
        plain_dir.to_str().expect("plain folder"),
    ]);
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("no bark or leaf textures"), "{stderr}");

    // A single tree is refused with a clear reason too.
    let output = grove(&[
        "atlas",
        "--preset",
        "oak",
        "--out",
        plain_dir.to_str().expect("plain folder"),
    ]);
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("needs a forest"), "{stderr}");

    // So is --atlas on for a single tree export.
    let single = grove(&[
        "export",
        "--preset",
        "oak",
        "--format",
        "glb",
        "--out",
        dir.path().join("single.glb").to_str().expect("single path"),
        "--atlas",
        "on",
    ]);
    assert!(!single.status.success());
    let stderr = String::from_utf8_lossy(&single.stderr);
    assert!(stderr.contains("needs a forest"), "{stderr}");
}

#[test]
fn the_app_explains_why_the_atlas_cannot_start() {
    let Ok(render_state) = gpu::headless_render_state() else {
        return;
    };
    let options = UiOptions {
        preset: Some("oak".to_owned()),
        lod_count: 3,
        theme: ThemeMode::Dark,
        leaf_texture: Some("assets/textures/leaf.png".to_owned()),
        file_path: "grove_atlas_test.json".to_owned(),
        wind_strength: 0.0,
    };
    let mut state = AppState::new(render_state.clone(), options).expect("app state");

    // A single tree has no forest to bake.
    let error = state
        .atlas_blocker()
        .expect_err("single tree blocks the bake");
    assert!(error.contains("needs a forest"), "{error}");
    state.start_atlas_bake();
    assert!(!state.atlas_running(), "no worker starts without a forest");
    assert!(
        state
            .log_lines()
            .iter()
            .any(|line| line.text.contains("needs a forest")),
        "the Output log has no clear reason"
    );

    // Forest mode with the leaf texture from the app can bake.
    state.set_scene_mode(SceneMode::Forest);
    assert_eq!(state.atlas_blocker(), Ok(()));

    // Forest mode without any texture names the missing textures.
    let plain_state = AppState::new(
        render_state,
        UiOptions {
            preset: Some("oak".to_owned()),
            lod_count: 3,
            theme: ThemeMode::Dark,
            leaf_texture: None,
            file_path: "grove_atlas_plain.json".to_owned(),
            wind_strength: 0.0,
        },
    )
    .expect("plain app state");
    let mut plain_state = plain_state;
    plain_state.set_scene_mode(SceneMode::Forest);
    let error = plain_state
        .atlas_blocker()
        .expect_err("no textures blocks the bake");
    assert!(error.contains("no bark or leaf textures"), "{error}");
    plain_state.start_atlas_bake();
    assert!(!plain_state.atlas_running());
    assert!(
        plain_state
            .log_lines()
            .iter()
            .any(|line| line.text.contains("no bark or leaf textures")),
        "the Output log has no clear reason"
    );
}
