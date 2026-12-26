//! Development tool: bake a small mixed forest atlas through the real Grove
//! interface and write the proof pictures into `docs/shots/atlas/`.
//!
//! It writes the app at 1440x900 and 1280x800 with the Forest atlas window
//! open, the bark and leaf atlas images themselves, the baked forest export,
//! and a `scene.json` that records how the pictures were made.
//!
//! Run with: `cargo run --release --bin render_atlas_shots`

use grove::model::Materials;
use grove::species::SpeciesFile;
use grove::theme::ThemeMode;
use grove::tree::forest::ForestSpecies;
use grove::ui_render::{self, RenderOptions};
use serde_json::{Value, json};
use std::fs;
use std::path::Path;

const OUTPUT_DIR: &str = "docs/shots/atlas";
const SIZES: [(u32, u32); 2] = [(1440, 900), (1280, 800)];
const BARK_TEXTURE: &str = "examples/textures/bark.png";
const LEAF_TEXTURE: &str = "assets/textures/leaf.png";
const DENSITY: f32 = 1.0;
const WIDTH: f32 = 38.0;
const DEPTH: f32 = 32.0;
const SPACING: f32 = 2.4;
const CLUSTER: f32 = 0.35;
const CLUSTER_SIZE: f32 = 9.0;

struct DemoSpecies {
    preset: &'static str,
    name: &'static str,
    share: f32,
    bark_color: [f32; 3],
    leaf_color: [f32; 3],
}

const SPECIES: [DemoSpecies; 4] = [
    DemoSpecies {
        preset: "oak",
        name: "Atlas oak",
        share: 40.0,
        bark_color: [0.56, 0.43, 0.32],
        leaf_color: [1.0, 1.0, 1.0],
    },
    DemoSpecies {
        preset: "pine",
        name: "Atlas pine",
        share: 25.0,
        bark_color: [0.50, 0.38, 0.30],
        leaf_color: [0.78, 0.92, 0.78],
    },
    DemoSpecies {
        preset: "birch",
        name: "Atlas birch",
        share: 20.0,
        bark_color: [0.80, 0.76, 0.70],
        leaf_color: [1.0, 0.96, 0.72],
    },
    DemoSpecies {
        preset: "palm",
        name: "Atlas palm",
        share: 15.0,
        bark_color: [0.68, 0.58, 0.46],
        leaf_color: [0.92, 0.86, 0.60],
    },
];

fn demo_species() -> Result<Vec<ForestSpecies>, String> {
    let mut out = Vec::new();
    for entry in &SPECIES {
        let preset = grove::presets::find_builtin(entry.preset)
            .ok_or_else(|| format!("No built-in preset named {}.", entry.preset))?;
        let mut materials = Materials {
            bark_color: entry.bark_color,
            leaf_color: entry.leaf_color,
            bark_texture: BARK_TEXTURE.to_owned(),
            leaf_texture: LEAF_TEXTURE.to_owned(),
            ..Materials::default()
        };
        // The saved species files use the same fields; keep the tiling at one
        // so each tile shows the texture once.
        materials.bark_tiling = 1.0;
        materials.leaf_tiling = 1.0;
        let definition = SpeciesFile::from_plant(entry.name, &preset.params, &materials);
        out.push(ForestSpecies::from_definition(definition, entry.share));
    }
    Ok(out)
}

fn main() -> Result<(), String> {
    let output = Path::new(OUTPUT_DIR);
    let export = output.join("export");
    fs::create_dir_all(&export).map_err(|e| format!("Cannot create {}: {e}", export.display()))?;
    for texture in [BARK_TEXTURE, LEAF_TEXTURE] {
        if !Path::new(texture).is_file() {
            return Err(format!("{texture} is missing."));
        }
    }
    let species = demo_species()?;
    let export_folder = format!("{}/", export.display());

    let mut first_atlas: Option<grove::export::atlas::AtlasView> = None;
    for (width, height) in SIZES {
        let options = RenderOptions {
            width,
            height,
            preset: "oak".to_owned(),
            theme: ThemeMode::Dark,
            forest: true,
            forest_species: species.clone(),
            forest_density: Some(DENSITY),
            forest_width: Some(WIDTH),
            forest_depth: Some(DEPTH),
            forest_spacing: Some(SPACING),
            forest_cluster: Some(CLUSTER),
            forest_cluster_size: Some(CLUSTER_SIZE),
            export_folder: Some(export_folder.clone()),
            atlas_preview: true,
            ..RenderOptions::default()
        };
        let rendered = ui_render::render(&options)?;
        let Some(atlas) = rendered.atlas.clone() else {
            return Err("The atlas preview did not bake an atlas.".to_owned());
        };
        if let Some(first) = &first_atlas {
            if first.bark != atlas.bark || first.leaf != atlas.leaf {
                return Err("The two screen sizes baked different atlas images.".to_owned());
            }
        } else {
            first_atlas = Some(atlas.clone());
        }
        let path = output.join(format!("atlas-{width}x{height}.png"));
        rendered
            .image
            .save(&path)
            .map_err(|e| format!("Cannot save {}: {e}", path.display()))?;
        println!(
            "{width}x{height} {} via {} saved to {}",
            atlas.summary,
            rendered.adapter,
            path.display()
        );
    }
    let atlas = first_atlas.ok_or_else(|| "No atlas was baked.".to_owned())?;

    // The atlas images themselves, next to the screenshots.
    let bark = atlas
        .bark
        .as_ref()
        .ok_or_else(|| "The bake wrote no bark atlas.".to_owned())?;
    let leaf = atlas
        .leaf
        .as_ref()
        .ok_or_else(|| "The bake wrote no leaf atlas.".to_owned())?;
    let bark_path = output.join("bark-atlas.png");
    let leaf_path = output.join("leaf-atlas.png");
    bark.save(&bark_path)
        .map_err(|e| format!("Cannot save {}: {e}", bark_path.display()))?;
    leaf.save(&leaf_path)
        .map_err(|e| format!("Cannot save {}: {e}", leaf_path.display()))?;
    println!("saved {} and {}", bark_path.display(), leaf_path.display());

    // The baked GLB of 12 full-detail trees is tens of megabytes, so the docs
    // folder keeps the manifest, the forest layout and both atlas PNGs. Run
    // `cargo run --release --bin render_atlas_shots` again to write the model.
    let model = export.join("forest.glb");
    let kept_files: Vec<String> = atlas
        .files
        .iter()
        .filter(|name| name.as_str() != "forest.glb")
        .cloned()
        .collect();
    let mut note = String::new();
    if model.exists() {
        let bytes = fs::metadata(&model).map(|meta| meta.len()).unwrap_or(0);
        fs::remove_file(&model).map_err(|e| format!("Cannot remove {}: {e}", model.display()))?;
        note = format!(
            "The bake also wrote export/forest.glb ({:.1} MB) and checked it; the model is left out of docs to keep the repository small. Run `cargo run --release --bin render_atlas_shots` again to write it.",
            bytes as f64 / (1024.0 * 1024.0)
        );
    }

    let species_json: Vec<Value> = SPECIES
        .iter()
        .map(|entry| {
            json!({
                "preset": entry.preset,
                "name": entry.name,
                "share": entry.share,
                "bark_color": entry.bark_color,
                "leaf_color": entry.leaf_color,
                "bark_texture": BARK_TEXTURE,
                "leaf_texture": LEAF_TEXTURE,
            })
        })
        .collect();
    let scene = json!({
        "version": 1,
        "title": "Forest texture atlas",
        "description": "A mixed forest of four species baked into one bark atlas and one leaf atlas. The app shows the Forest atlas window over the forest at 1440x900 and 1280x800. The atlases, atlas.json and forest.json are beside the shots; the baked forest.glb is checked in the bake but not kept in docs.",
        "tool": "cargo run --release --bin render_atlas_shots",
        "screenshots": ["atlas-1440x900.png", "atlas-1280x800.png"],
        "atlas_images": {
            "bark": "bark-atlas.png",
            "leaf": "leaf-atlas.png",
        },
        "baked_export": {
            "folder": "export/",
            "files": kept_files,
            "note": note,
        },
        "sources": {
            "base_preset": "oak",
            "species": species_json,
        },
        "settings": {
            "theme": "dark",
            "mode": "forest",
            "theme_preset": "oak",
            "forest": {
                "density": DENSITY,
                "width": WIDTH,
                "depth": DEPTH,
                "spacing": SPACING,
                "cluster_strength": CLUSTER,
                "cluster_size": CLUSTER_SIZE,
                "seed": grove::tree::forest::ForestParams::default().seed,
            },
            "atlas": {
                "format": "glb",
                "padding": atlas.padding,
                "max_size": grove::export::atlas::DEFAULT_MAX_SIZE,
            },
        },
        "result": {
            "trees": atlas.trees,
            "bark_tiles": atlas.bark_tiles,
            "leaf_tiles": atlas.leaf_tiles,
            "bark_size": atlas.bark_size,
            "leaf_size": atlas.leaf_size,
            "remapped_uvs": atlas.remapped_vertices,
            "padding": atlas.padding,
            "summary": atlas.summary,
        },
    });
    let scene_path = output.join("scene.json");
    let mut text = serde_json::to_string_pretty(&scene)
        .map_err(|e| format!("Cannot write scene JSON: {e}"))?;
    text.push('\n');
    fs::write(&scene_path, text)
        .map_err(|e| format!("Cannot write {}: {e}", scene_path.display()))?;
    println!("saved {}", scene_path.display());
    Ok(())
}
