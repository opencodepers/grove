//! Seasons: look math, palette overrides, leaf density, round-trips in
//! species, presets and forest files, exports, the CLI and headless renders.

use grove::agent;
use grove::app::AppState;
use grove::export::forest::forest_json_text;
use grove::gpu;
use grove::model::{Materials, TreeParams, Wind};
use grove::reuse::{self, PresetKind, SetupPreset};
use grove::scene::SceneFile;
use grove::species::SpeciesFile;
use grove::theme::ThemeMode;
use grove::tree::forest::{ForestParams, ForestScene, ForestSpecies, ForestVariation, SceneMode};
use grove::tree::season::{
    Season, SeasonColour, SeasonPalette, clean_colour, season_colours, seasonal_leaf_density,
    seasonal_materials, seasonal_params, seasonal_snow, snow_color, snow_cover, tint_colour,
};
use image::{RgbImage, RgbaImage};
use serde_json::Value;
use std::path::Path;
use std::process::Command;

fn params() -> TreeParams {
    TreeParams {
        branch_count: 3,
        children_per_split: 2,
        levels: 2,
        leaf_density: 0.65,
        radial_segments: 4,
        segments_per_branch: 2,
        ..TreeParams::default()
    }
}

fn base_materials() -> Materials {
    Materials {
        bark_color: [0.36, 0.27, 0.19],
        leaf_color: [0.31, 0.55, 0.22],
        ..Materials::default()
    }
}

fn base_scene() -> SceneFile {
    SceneFile::new(params(), base_materials(), Wind::default(), 2, 1.0)
}

fn close(a: [f32; 3], b: [f32; 3]) -> bool {
    (0..3).all(|i| (a[i] - b[i]).abs() < 1e-4)
}

fn grove(args: &[String]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_grove"))
        .args(args)
        .output()
        .expect("run grove")
}

fn leaf_triangles(tree: &grove::mesh::TreeMesh) -> usize {
    tree.leaves.indices.len() / 3
}

fn mean_color(image: &RgbImage) -> [f32; 3] {
    let mut sum = [0.0f64; 3];
    for pixel in image.pixels() {
        for channel in 0..3 {
            sum[channel] += pixel[channel] as f64;
        }
    }
    let count = (image.width() * image.height()).max(1) as f64;
    [
        (sum[0] / count) as f32,
        (sum[1] / count) as f32,
        (sum[2] / count) as f32,
    ]
}

fn bright_pixels(image: &RgbImage) -> usize {
    image
        .pixels()
        .filter(|p| p[0] > 170 && p[1] > 170 && p[2] > 170)
        .count()
}

#[test]
fn season_look_values_and_blend_math() {
    assert_eq!(Season::ALL.len(), 4);
    assert_eq!(Season::default(), Season::Summer);
    for season in Season::ALL {
        assert_eq!(Season::parse(season.label()).expect("parse label"), season);
        assert_eq!(Season::parse(season.id()).expect("parse id"), season);
        assert_eq!(season.previous().next(), season);
        assert_eq!(season.next().previous(), season);
        assert_eq!(season.look_at(1.0), season.look());
        assert_eq!(season.look_at(0.0), season.previous().look());
    }
    assert_eq!(Season::parse(" AUTUMN "), Some(Season::Autumn));
    assert_eq!(Season::parse("fall"), Some(Season::Autumn));
    assert_eq!(Season::parse("monsoon"), None);

    // Summer is the neutral season, so old trees look unchanged.
    let summer = Season::Summer.look();
    assert_eq!(summer.leaf_tint, [1.0, 1.0, 1.0]);
    assert_eq!(summer.bark_tint, [1.0, 1.0, 1.0]);
    assert_eq!(summer.leaf_density, 1.0);
    assert_eq!(summer.snow, 0.0);

    // Every season carries a leaf tint, density, bark tint and snow amount.
    let winter = Season::Winter.look();
    assert!(winter.leaf_density < 0.2, "Winter drops most leaves");
    assert!(winter.snow > 0.5, "Winter adds snow");
    assert!(
        winter.bark_tint[2] > winter.bark_tint[0],
        "Winter bark cools"
    );
    let autumn = Season::Autumn.look();
    assert!(autumn.leaf_tint[0] > 1.5 && autumn.leaf_tint[1] < 1.0);
    assert!(autumn.leaf_density < 1.0);
    let spring = Season::Spring.look();
    assert!(spring.leaf_tint[1] > 1.0 && spring.leaf_tint[2] < 1.0);

    // Midpoint blend, clamping and non-finite amounts.
    let half = Season::Winter.look_at(0.5);
    let expect = (winter.leaf_density + autumn.leaf_density) / 2.0;
    assert!((half.leaf_density - expect).abs() < 1e-5);
    assert!((half.snow - winter.snow / 2.0).abs() < 1e-5);
    assert_eq!(Season::Winter.look_at(-3.0), Season::Autumn.look());
    assert_eq!(Season::Winter.look_at(9.0), Season::Winter.look());
    assert_eq!(Season::Winter.look_at(f32::NAN), Season::Winter.look());
}

#[test]
fn tint_math_clamps_and_survives_bad_input() {
    assert_eq!(
        tint_colour([0.5, 0.5, 0.5], [2.0, 0.5, 3.0]),
        [1.0, 0.25, 1.0]
    );
    assert_eq!(
        tint_colour([0.4, 0.4, 0.4], [-1.0, 0.0, 1.0]),
        [0.0, 0.0, 0.4]
    );
    assert_eq!(
        tint_colour([f32::NAN, 0.5, f32::INFINITY], [1.0, f32::NAN, 1.0]),
        [0.0, 0.5, 0.0],
        "non-finite input never leaks"
    );
    assert_eq!(clean_colour([1.4, -0.2, f32::NAN]), [1.0, 0.0, 0.0]);

    // Summer keeps the base colours and has no snow.
    let base = base_materials();
    let summer = seasonal_materials(&base, Season::Summer, 1.0);
    assert_eq!(summer.leaf_color, base.leaf_color);
    assert_eq!(summer.bark_color, base.bark_color);
    assert_eq!(summer.snow, 0.0);

    // Autumn pushes the leaf colour red and clamps at 1; winter cools bark.
    let autumn = seasonal_materials(&base, Season::Autumn, 1.0);
    let base_red = base.leaf_color[0] / base.leaf_color[1];
    let autumn_red = autumn.leaf_color[0] / autumn.leaf_color[1];
    assert!(
        autumn_red > base_red + 1.0,
        "autumn leaf should be far warmer: {autumn_red} vs {base_red}"
    );
    assert!(autumn.leaf_color[0] <= 1.0 && autumn.leaf_color[1] >= 0.0);
    let winter = seasonal_materials(&base, Season::Winter, 1.0);
    let base_cool = base.bark_color[2] / base.bark_color[0];
    let winter_cool = winter.bark_color[2] / winter.bark_color[0];
    assert!(winter_cool > base_cool, "winter bark should be cooler");
    assert_eq!(winter.snow, Season::Winter.look().snow);

    // Snow lands on upward faces and never on the underside.
    assert_eq!(snow_cover(1.0, 1.0), 0.88);
    assert_eq!(snow_cover(-1.0, 1.0), 0.0);
    assert_eq!(snow_cover(0.20, 0.85), 0.0, "below 0.20 nothing sticks");
    assert!(snow_cover(0.5, 0.85) > 0.0);
    assert!(snow_cover(0.5, 0.85) < snow_cover(0.85, 0.85));
    assert!(snow_cover(0.85, 0.85) > 0.7);
    assert_eq!(snow_cover(1.0, 0.0), 0.0);
    assert_eq!(snow_cover(f32::NAN, 0.5), 0.0);
}

#[test]
fn palette_overrides_let_species_differ_per_season() {
    let oak = Materials {
        season_colors: SeasonPalette {
            autumn: Some(SeasonColour {
                leaf: Some([0.82, 0.32, 0.08]),
                bark: Some([0.42, 0.32, 0.24]),
            }),
            ..SeasonPalette::default()
        },
        ..base_materials()
    };
    let maple = Materials {
        season_colors: SeasonPalette {
            autumn: Some(SeasonColour {
                leaf: Some([0.92, 0.16, 0.10]),
                bark: None,
            }),
            ..SeasonPalette::default()
        },
        ..base_materials()
    };
    let plain = base_materials();
    let oak_autumn = seasonal_materials(&oak, Season::Autumn, 1.0);
    let maple_autumn = seasonal_materials(&maple, Season::Autumn, 1.0);
    let plain_autumn = seasonal_materials(&plain, Season::Autumn, 1.0);
    assert_eq!(oak_autumn.leaf_color, [0.82, 0.32, 0.08]);
    assert_eq!(maple_autumn.leaf_color, [0.92, 0.16, 0.10]);
    assert_ne!(oak_autumn.leaf_color, maple_autumn.leaf_color);
    assert_eq!(oak_autumn.bark_color, [0.42, 0.32, 0.24]);
    assert_ne!(oak_autumn.bark_color, plain_autumn.bark_color);
    // The override only applies to its season.
    let oak_summer = seasonal_materials(&oak, Season::Summer, 1.0);
    assert_eq!(oak_summer.leaf_color, base_materials().leaf_color);
    // Overridden colours keep travelling on the copy.
    assert_eq!(oak_autumn.season_colors, oak.season_colors);

    // A blend mixes the effective colours of the two neighbouring seasons.
    let (leaf, bark) = season_colours(
        oak.leaf_color,
        oak.bark_color,
        &oak.season_colors,
        Season::Autumn,
        0.5,
    );
    assert!(close(leaf, [0.565, 0.435, 0.15]));
    assert!(close(bark, [0.39, 0.295, 0.215]));

    // Palette JSON skips empty fields and round-trips.
    let json = serde_json::to_string(&oak.season_colors).expect("palette json");
    assert!(!json.contains("spring"));
    let back: SeasonPalette = serde_json::from_str(&json).expect("palette back");
    assert_eq!(back, oak.season_colors);
}

#[test]
fn leaf_density_at_zero_and_one() {
    // Amount 0 is the previous season, amount 1 the selected one.
    assert_eq!(seasonal_leaf_density(1.0, Season::Summer, 1.0), 1.0);
    assert_eq!(seasonal_leaf_density(1.0, Season::Winter, 1.0), 0.12);
    assert_eq!(seasonal_leaf_density(1.0, Season::Winter, 0.0), 0.90);
    assert_eq!(seasonal_leaf_density(1.0, Season::Autumn, 1.0), 0.90);
    assert_eq!(seasonal_leaf_density(1.0, Season::Autumn, 0.0), 1.0);
    assert_eq!(seasonal_leaf_density(0.0, Season::Summer, 1.0), 0.0);
    assert_eq!(seasonal_leaf_density(0.0, Season::Winter, 1.0), 0.0);
    assert_eq!(seasonal_leaf_density(1.0, Season::Spring, 1.0), 0.85);
    assert_eq!(seasonal_leaf_density(0.8, Season::Winter, 1.0), 0.8 * 0.12);
    assert!((seasonal_leaf_density(1.0, Season::Winter, 0.5) - 0.51).abs() < 1e-6);
    assert_eq!(seasonal_leaf_density(f32::NAN, Season::Summer, 1.0), 0.0);
    assert_eq!(seasonal_snow(Season::Summer, 1.0), 0.0);
    assert_eq!(seasonal_snow(Season::Winter, 1.0), 0.85);
    assert_eq!(seasonal_snow(Season::Winter, 0.0), 0.0);

    // A tree with density 0 keeps no leaf triangle; density 1 keeps leaves.
    let no_leaves = grove::generator::generate_grown(
        &seasonal_params(&params(), Season::Summer, 1.0).tap_density(0.0),
        1.0,
    );
    let full =
        grove::generator::generate_grown(&seasonal_params(&params(), Season::Summer, 1.0), 1.0);
    let winter =
        grove::generator::generate_grown(&seasonal_params(&params(), Season::Winter, 1.0), 1.0);
    assert_eq!(leaf_triangles(&no_leaves), 0);
    assert!(leaf_triangles(&full) > 0);
    assert!(
        leaf_triangles(&winter) * 4 < leaf_triangles(&full),
        "winter should drop most leaves: {} vs {}",
        leaf_triangles(&winter),
        leaf_triangles(&full)
    );
    // The season does not touch bark geometry.
    assert_eq!(winter.bark.indices.len(), full.bark.indices.len());
}

trait DensityTap {
    fn tap_density(self, density: f32) -> Self;
}

impl DensityTap for TreeParams {
    fn tap_density(mut self, density: f32) -> Self {
        self.leaf_density = density;
        self
    }
}

#[test]
fn season_round_trips_in_species_scenes_and_presets() {
    // Species file.
    let palette = SeasonPalette {
        autumn: Some(SeasonColour {
            leaf: Some([0.80, 0.28, 0.09]),
            bark: Some([0.40, 0.31, 0.23]),
        }),
        ..SeasonPalette::default()
    };
    let materials = Materials {
        season_colors: palette.clone(),
        ..base_materials()
    };
    let species = SpeciesFile::from_plant("Season oak", &params(), &materials)
        .with_season(Season::Autumn, 0.6);
    let species_json = species.to_json().expect("species json");
    assert!(species_json.contains("\"season\": \"Autumn\""));
    assert!(species_json.contains("\"season_amount\": 0.6"));
    assert!(species_json.contains("season_colors"));
    let species_back = SpeciesFile::from_json(&species_json).expect("species back");
    assert_eq!(species_back, species);
    assert_eq!(species_back.season, Season::Autumn);
    assert_eq!(species_back.season_amount, 0.6);
    assert_eq!(species_back.materials.season_colors, palette);

    // Scene file.
    let mut scene = base_scene();
    scene.season = Season::Winter;
    scene.season_amount = 0.7;
    scene.materials = materials.clone();
    let scene_json = scene.to_json().expect("scene json");
    let scene_back = SceneFile::from_json(&scene_json).expect("scene back");
    assert_eq!(scene_back, scene);
    assert_eq!(scene_back.season, Season::Winter);
    assert_eq!(scene_back.season_amount, 0.7);
    assert_eq!(scene_back.materials.season_colors, palette);
    let dir = tempfile::tempdir().expect("temp dir");
    let scene_path = dir.path().join("season.json");
    grove::scene::save_scene(&scene_path, &scene).expect("save scene");
    let loaded = grove::scene::load_scene(&scene_path).expect("load scene");
    assert_eq!(loaded.season, Season::Winter);
    assert_eq!(loaded.season_amount, 0.7);

    // Plant preset keeps the species season and palette.
    let plant = SetupPreset::from_species("Autumn oak plant", species.clone());
    let plant_back =
        SetupPreset::from_json(&plant.to_json().expect("plant json")).expect("plant back");
    assert_eq!(plant_back, plant);
    let plant_scene = plant_back.to_scene().expect("plant scene");
    assert_eq!(plant_scene.season, Season::Autumn);
    assert_eq!(plant_scene.season_amount, 0.6);
    assert_eq!(plant_scene.materials.season_colors, palette);

    // Forest preset keeps the forest season and the per-entry override.
    let maple = SpeciesFile::from_plant("Season maple", &params(), &base_materials());
    let mut forest = ForestParams {
        count: 6,
        width: 12.0,
        depth: 12.0,
        season: Season::Autumn,
        season_amount: 0.7,
        ..ForestParams::default()
    };
    let mut oak_entry = ForestSpecies::from_definition(species.clone(), 60.0);
    oak_entry.season = Some(Season::Autumn);
    let mut maple_entry = ForestSpecies::from_definition(maple, 40.0);
    maple_entry.season = Some(Season::Winter);
    maple_entry.season_amount = Some(0.9);
    forest.species = vec![oak_entry, maple_entry];
    let forest_preset = SetupPreset::from_forest("Season mixed forest", &forest, &species);
    let forest_back = SetupPreset::from_json(&forest_preset.to_json().expect("forest json"))
        .expect("forest preset back");
    assert_eq!(forest_back, forest_preset);
    let forest_scene = forest_back.to_scene().expect("forest scene");
    assert_eq!(forest_scene.forest.season, Season::Autumn);
    assert_eq!(forest_scene.forest.season_amount, 0.7);
    assert_eq!(forest_scene.season, Season::Autumn);
    assert_eq!(forest_scene.season_amount, 0.7);
    assert_eq!(forest_scene.forest.species[0].season, Some(Season::Autumn));
    assert_eq!(forest_scene.forest.species[1].season, Some(Season::Winter));
    assert_eq!(forest_scene.forest.species[1].season_amount, Some(0.9));
    assert_eq!(
        forest_scene.forest.species[0]
            .definition
            .as_ref()
            .expect("embedded oak")
            .materials
            .season_colors,
        palette
    );

    // Project preset keeps the whole scene season.
    let camera = grove::camera::OrbitCamera::default();
    let project = reuse::preset_from_scene(PresetKind::Project, "Season project", &scene, &camera);
    let project_back =
        SetupPreset::from_json(&project.to_json().expect("project json")).expect("project back");
    assert_eq!(project_back, project);
    let project_scene = project_back.to_scene().expect("project scene");
    assert_eq!(project_scene.season, Season::Winter);
    assert_eq!(project_scene.season_amount, 0.7);
    assert_eq!(project_scene.materials.season_colors, palette);

    // A plant preset made from a scene carries the scene season too.
    let from_scene = reuse::preset_from_scene(PresetKind::Plant, "From scene", &scene, &camera);
    let from_scene_species = &from_scene.species[0]
        .definition
        .as_ref()
        .expect("species")
        .clone();
    assert_eq!(from_scene_species.season, Season::Winter);
    assert_eq!(from_scene_species.season_amount, 0.7);
}

#[test]
fn forest_files_and_builds_carry_season_and_override() {
    let oak = SpeciesFile::from_plant(
        "Autumn oak",
        &params(),
        &Materials {
            season_colors: SeasonPalette {
                autumn: Some(SeasonColour {
                    leaf: Some([0.82, 0.30, 0.08]),
                    bark: None,
                }),
                ..SeasonPalette::default()
            },
            ..base_materials()
        },
    );
    let maple = SpeciesFile::from_plant(
        "Autumn maple",
        &params(),
        &Materials {
            season_colors: SeasonPalette {
                autumn: Some(SeasonColour {
                    leaf: Some([0.93, 0.14, 0.10]),
                    bark: None,
                }),
                ..SeasonPalette::default()
            },
            ..base_materials()
        },
    );
    let mut forest = ForestParams {
        count: 4,
        width: 10.0,
        depth: 10.0,
        season: Season::Autumn,
        season_amount: 1.0,
        ..ForestParams::default()
    };
    forest.species = vec![
        ForestSpecies::from_definition(oak.clone(), 50.0),
        ForestSpecies::from_definition(maple.clone(), 50.0),
    ];
    let built = ForestScene::build_export_at_with_variation_and_materials(
        &params(),
        &base_materials(),
        &forest,
        &ForestVariation::default(),
        1.0,
        0,
    );
    assert_eq!(built.trees.len(), 4);
    let mut oak_leaf = None;
    let mut maple_leaf = None;
    for tree in &built.trees {
        assert_eq!(tree.season, Season::Autumn);
        assert_eq!(tree.season_amount, 1.0);
        match tree.species_name.as_str() {
            "Autumn oak" => oak_leaf = Some(tree.materials.leaf_color),
            "Autumn maple" => maple_leaf = Some(tree.materials.leaf_color),
            other => panic!("unexpected species {other}"),
        }
    }
    let oak_leaf = oak_leaf.expect("an oak tree");
    let maple_leaf = maple_leaf.expect("a maple tree");
    assert_eq!(oak_leaf, [0.82, 0.30, 0.08]);
    assert_eq!(maple_leaf, [0.93, 0.14, 0.10]);
    assert_ne!(oak_leaf, maple_leaf, "oak and maple differ in autumn");

    // forest.json carries the season top-level and per tree.
    let text = forest_json_text(&built.trees).expect("forest json");
    let value: Value = serde_json::from_str(&text).expect("forest json value");
    assert_eq!(value["season"], "autumn");
    assert_eq!(value["season_amount"], 1.0);
    for entry in value["trees"].as_array().expect("trees") {
        assert_eq!(entry["season"], "autumn");
        assert_eq!(entry["season_amount"], 1.0);
    }

    // A per-entry season override changes only that species.
    forest.species[1].season = Some(Season::Winter);
    forest.species[1].season_amount = Some(0.8);
    let winter_built = ForestScene::build_export_at_with_variation_and_materials(
        &params(),
        &base_materials(),
        &forest,
        &ForestVariation::default(),
        1.0,
        0,
    );
    for tree in &winter_built.trees {
        if tree.species_name == "Autumn maple" {
            assert_eq!(tree.season, Season::Winter);
            assert_eq!(tree.season_amount, 0.8);
            assert_eq!(tree.materials.snow, 0.85 * 0.8);
        } else {
            assert_eq!(tree.season, Season::Autumn);
            assert_eq!(tree.materials.snow, 0.0);
        }
    }
    let winter_json: Value =
        serde_json::from_str(&forest_json_text(&winter_built.trees).expect("json")).expect("value");
    let entries = winter_json["trees"].as_array().expect("trees");
    let has_winter = entries.iter().any(|entry| entry["season"] == "winter");
    let has_autumn = entries.iter().any(|entry| entry["season"] == "autumn");
    assert!(has_winter && has_autumn);

    // ForestParams itself saves and loads season through the CLI forest file.
    let winter_forest = ForestParams {
        season: Season::Winter,
        season_amount: 0.65,
        ..forest.clone()
    };
    let forest_dir = tempfile::tempdir().expect("temp dir");
    let forest_path = forest_dir.path().join("forest_style.json");
    std::fs::write(
        &forest_path,
        serde_json::to_string_pretty(&winter_forest).expect("forest params json"),
    )
    .expect("write forest file");
    let loaded = agent::load_forest_file(&forest_path).expect("load forest file");
    assert_eq!(loaded.season, Season::Winter);
    assert_eq!(loaded.season_amount, 0.65);
}

#[test]
fn exports_carry_seasonal_colours_density_and_snow() {
    let dir = tempfile::tempdir().expect("temp dir");
    let materials = base_materials();

    // Summer: neutral, no snow material, the old material count stays two.
    // Ground props are off so the material list holds season materials only.
    let mut summer_scene = base_scene();
    summer_scene.ground_props.on = false;
    let summer_glb = dir.path().join("summer.glb");
    agent::export_scene_with_atlas(
        &summer_scene,
        "glb",
        &summer_glb,
        &Default::default(),
        Default::default(),
        false,
        None,
    )
    .expect("export summer glb");
    let summer_doc = gltf::Gltf::open(&summer_glb)
        .expect("open summer glb")
        .document;
    let summer_mats: Vec<String> = summer_doc
        .materials()
        .map(|m| m.name().unwrap_or("").to_owned())
        .collect();
    assert_eq!(summer_mats, vec!["bark", "leaves"]);
    let summer_leaf_tris: usize = summer_doc
        .meshes()
        .flat_map(|mesh| mesh.primitives())
        .filter(|p| p.material().index() == Some(1))
        .map(|p| p.indices().map(|i| i.count()).unwrap_or(0))
        .sum();

    // Winter: snow material, snowy primitives, fewer leaf triangles.
    let mut winter_scene = base_scene();
    winter_scene.ground_props.on = false;
    winter_scene.season = Season::Winter;
    let winter_glb = dir.path().join("winter.glb");
    agent::export_scene_with_atlas(
        &winter_scene,
        "glb",
        &winter_glb,
        &Default::default(),
        Default::default(),
        false,
        None,
    )
    .expect("export winter glb");
    let winter_doc = gltf::Gltf::open(&winter_glb)
        .expect("open winter glb")
        .document;
    let winter_mats: Vec<String> = winter_doc
        .materials()
        .map(|m| m.name().unwrap_or("").to_owned())
        .collect();
    assert_eq!(winter_mats, vec!["bark", "leaves", "snow"]);
    let winter_leaf = winter_doc
        .materials()
        .find(|m| m.name() == Some("leaves"))
        .expect("leaf material");
    let expected_leaf = seasonal_materials(&materials, Season::Winter, 1.0).linear_leaves();
    let factor = winter_leaf.pbr_metallic_roughness().base_color_factor();
    for channel in 0..3 {
        assert!(
            (factor[channel] - expected_leaf[channel]).abs() < 1e-3,
            "leaf baseColorFactor channel {channel}: {} vs {}",
            factor[channel],
            expected_leaf[channel]
        );
    }
    let snow = winter_doc
        .materials()
        .find(|m| m.name() == Some("snow"))
        .expect("snow material");
    assert!(snow.pbr_metallic_roughness().base_color_factor()[0] > 0.75);
    let snow_primitives: usize = winter_doc
        .meshes()
        .flat_map(|m| m.primitives())
        .filter(|p| p.material().index() == Some(2))
        .count();
    assert!(snow_primitives > 0, "snow should cover upward faces");
    let winter_leaf_tris: usize = winter_doc
        .meshes()
        .flat_map(|mesh| mesh.primitives())
        .filter(|p| p.material().index() == Some(1))
        .map(|p| p.indices().map(|i| i.count()).unwrap_or(0))
        .sum();
    assert!(
        winter_leaf_tris * 4 < summer_leaf_tris,
        "winter glTF should drop most leaves: {winter_leaf_tris} vs {summer_leaf_tris}"
    );

    // Billboards bake the seasonal tree and its snow.
    let winter_tree =
        grove::generator::generate_grown(&seasonal_params(&params(), Season::Winter, 1.0), 1.0);
    let summer_billboard = grove::tree::billboard::bake_with_settings(
        &grove::generator::generate_grown(&params(), 1.0),
        &materials,
        2,
        Default::default(),
    )
    .expect("summer billboard");
    let winter_billboard = grove::tree::billboard::bake_with_settings(
        &winter_tree,
        &seasonal_materials(&materials, Season::Winter, 1.0),
        2,
        Default::default(),
    )
    .expect("winter billboard");
    let count_white = |image: &RgbaImage| {
        image
            .pixels()
            .filter(|p| p[0] > 170 && p[1] > 170 && p[2] > 170 && p[3] > 128)
            .count()
    };
    assert!(
        count_white(&winter_billboard.texture) > count_white(&summer_billboard.texture),
        "a winter billboard should show snow"
    );

    // Autumn: warm leaf colour in the glTF and the OBJ, no snow.
    let mut autumn_scene = base_scene();
    autumn_scene.ground_props.on = false;
    autumn_scene.season = Season::Autumn;
    autumn_scene.season_amount = 0.7;
    let autumn_obj = dir.path().join("autumn.obj");
    agent::export_scene_with_atlas(
        &autumn_scene,
        "obj",
        &autumn_obj,
        &Default::default(),
        Default::default(),
        false,
        None,
    )
    .expect("export autumn obj");
    let obj = std::fs::read_to_string(&autumn_obj).expect("read obj");
    let mtl = std::fs::read_to_string(dir.path().join("autumn.mtl")).expect("read mtl");
    assert!(!mtl.contains("newmtl Snow"), "autumn has no snow");
    assert!(!obj.contains("usemtl Snow"));
    let autumn_leaf = seasonal_materials(&materials, Season::Autumn, 0.7).leaf_color;
    let expected_kd = format!(
        "Kd {:.5} {:.5} {:.5}",
        autumn_leaf[0], autumn_leaf[1], autumn_leaf[2]
    );
    assert!(mtl.contains(&expected_kd), "MTL should have {expected_kd}");

    // Winter OBJ: Snow material and at least one Snow face group.
    let winter_obj = dir.path().join("winter.obj");
    agent::export_scene_with_atlas(
        &winter_scene,
        "obj",
        &winter_obj,
        &Default::default(),
        Default::default(),
        false,
        None,
    )
    .expect("export winter obj");
    let winter_mtl = std::fs::read_to_string(dir.path().join("winter.mtl")).expect("read mtl");
    let winter_text = std::fs::read_to_string(&winter_obj).expect("read obj");
    assert!(winter_mtl.contains("newmtl Snow"));
    let snow = snow_color();
    assert!(winter_mtl.contains(&format!("Kd {:.5} {:.5} {:.5}", snow[0], snow[1], snow[2])));
    assert!(winter_text.contains("usemtl Snow"));
    assert!(!winter_text.contains("map_Kd"), "no texture was set");
}

#[test]
fn forest_exports_show_per_species_seasons() {
    let dir = tempfile::tempdir().expect("temp dir");
    let oak = SpeciesFile::from_plant(
        "Oak",
        &params(),
        &Materials {
            season_colors: SeasonPalette {
                autumn: Some(SeasonColour {
                    leaf: Some([0.80, 0.30, 0.08]),
                    bark: None,
                }),
                ..SeasonPalette::default()
            },
            ..base_materials()
        },
    );
    let maple = SpeciesFile::from_plant(
        "Maple",
        &params(),
        &Materials {
            season_colors: SeasonPalette {
                autumn: Some(SeasonColour {
                    leaf: Some([0.92, 0.15, 0.10]),
                    bark: None,
                }),
                ..SeasonPalette::default()
            },
            ..base_materials()
        },
    );
    let mut scene = base_scene();
    scene.mode = SceneMode::Forest;
    scene.season = Season::Autumn;
    scene.season_amount = 1.0;
    scene.forest = ForestParams {
        count: 4,
        width: 10.0,
        depth: 10.0,
        season: Season::Autumn,
        season_amount: 1.0,
        ..ForestParams::default()
    };
    scene.forest.species = vec![
        ForestSpecies::from_definition(oak, 50.0),
        ForestSpecies::from_definition(maple, 50.0),
    ];
    let glb = dir.path().join("forest.glb");
    let summary = agent::export_scene_with_atlas(
        &scene,
        "glb",
        &glb,
        &Default::default(),
        Default::default(),
        false,
        None,
    )
    .expect("export forest glb");
    assert!(summary.contains("forest glTF"), "{summary}");
    let doc = gltf::Gltf::open(&glb).expect("open forest glb").document;
    let names: Vec<String> = doc
        .materials()
        .map(|m| m.name().unwrap_or("").to_owned())
        .collect();
    assert!(names.contains(&"oak_leaves".to_owned()), "{names:?}");
    assert!(names.contains(&"maple_leaves".to_owned()), "{names:?}");
    let oak_mat = doc
        .materials()
        .find(|m| m.name() == Some("oak_leaves"))
        .expect("oak leaves");
    let maple_mat = doc
        .materials()
        .find(|m| m.name() == Some("maple_leaves"))
        .expect("maple leaves");
    let oak_factor = oak_mat.pbr_metallic_roughness().base_color_factor();
    let maple_factor = maple_mat.pbr_metallic_roughness().base_color_factor();
    assert!(
        oak_factor[0] != maple_factor[0] || oak_factor[1] != maple_factor[1],
        "oak and maple must differ in the exported forest"
    );
    let json: Value = serde_json::from_str(
        &std::fs::read_to_string(dir.path().join("forest.json")).expect("forest json"),
    )
    .expect("forest json value");
    assert_eq!(json["season"], "autumn");
    assert_eq!(json["season_amount"], 1.0);
    assert_eq!(json["tree_count"], 4);

    // Winter forest export adds snow and keeps fewer leaves.
    let mut winter = scene.clone();
    winter.season = Season::Winter;
    winter.forest.season = Season::Winter;
    let winter_glb = dir.path().join("winter_forest.glb");
    agent::export_scene_with_atlas(
        &winter,
        "glb",
        &winter_glb,
        &Default::default(),
        Default::default(),
        false,
        None,
    )
    .expect("export winter forest");
    let winter_doc = gltf::Gltf::open(&winter_glb)
        .expect("open winter forest")
        .document;
    let winter_names: Vec<String> = winter_doc
        .materials()
        .map(|m| m.name().unwrap_or("").to_owned())
        .collect();
    assert!(
        winter_names.contains(&"snow".to_owned()),
        "{winter_names:?}"
    );
    let winter_json: Value = serde_json::from_str(
        &std::fs::read_to_string(dir.path().join("winter_forest.json")).unwrap_or_else(|_| {
            std::fs::read_to_string(dir.path().join("forest.json")).expect("forest json")
        }),
    )
    .expect("forest json value");
    assert_eq!(winter_json["season"], "winter");
}

#[test]
fn headless_render_each_season() {
    let dir = tempfile::tempdir().expect("temp dir");
    let mut images = Vec::new();
    let mut triangle_counts = Vec::new();
    for season in Season::ALL {
        let mut scene = base_scene();
        scene.season = season;
        let path = dir.path().join(format!("{}.png", season.id()));
        let summary = agent::render_scene(&scene, &path, 280, 220, "lit")
            .unwrap_or_else(|e| panic!("{}: {e}", season.label()));
        let count: usize = summary
            .split(" (")
            .nth(1)
            .and_then(|rest| rest.split(" triangles").next())
            .and_then(|text| text.parse().ok())
            .unwrap_or(0);
        assert!(count > 0, "{} has no triangle: {summary}", season.label());
        triangle_counts.push(count);
        let image = image::open(&path)
            .unwrap_or_else(|e| panic!("open {}: {e}", path.display()))
            .to_rgb8();
        assert_eq!(image.dimensions(), (280, 220));
        images.push((season, image));
    }
    // Every season looks different from the others.
    for i in 0..images.len() {
        for j in (i + 1)..images.len() {
            assert_ne!(
                images[i].1.as_raw(),
                images[j].1.as_raw(),
                "{} and {} rendered the same picture",
                images[i].0.label(),
                images[j].0.label()
            );
        }
    }
    // Winter has the fewest triangles; summer the most.
    let summer = Season::ALL
        .iter()
        .position(|s| *s == Season::Summer)
        .unwrap();
    let winter = Season::ALL
        .iter()
        .position(|s| *s == Season::Winter)
        .unwrap();
    assert!(triangle_counts[winter] * 3 < triangle_counts[summer]);
    // Winter has more near-white pixels from the snow.
    let summer_image = &images[summer].1;
    let winter_image = &images[winter].1;
    assert!(
        bright_pixels(winter_image) > bright_pixels(summer_image),
        "winter snow should add white pixels: {} vs {}",
        bright_pixels(winter_image),
        bright_pixels(summer_image)
    );
    // Autumn is warmer than summer in the rendered pixels.
    let autumn = Season::ALL
        .iter()
        .position(|s| *s == Season::Autumn)
        .unwrap();
    let summer_mean = mean_color(summer_image);
    let autumn_mean = mean_color(&images[autumn].1);
    let summer_warm = summer_mean[0] / summer_mean[1].max(1.0);
    let autumn_warm = autumn_mean[0] / autumn_mean[1].max(1.0);
    assert!(
        autumn_warm > summer_warm,
        "autumn should render warmer: {autumn_warm} vs {summer_warm}"
    );
}

#[test]
fn cli_render_accepts_season_and_amount() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = |name: &str| dir.path().join(name).to_str().expect("path").to_owned();

    let autumn = path("autumn.png");
    let output = grove(&[
        "render".to_owned(),
        "--preset".to_owned(),
        "oak".to_owned(),
        "--season".to_owned(),
        "autumn".to_owned(),
        "--season-amount".to_owned(),
        "0.7".to_owned(),
        "--size".to_owned(),
        "240x180".to_owned(),
        "--out".to_owned(),
        autumn.clone(),
    ]);
    assert!(
        output.status.success(),
        "render failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let autumn_image = image::open(&autumn).expect("autumn png").to_rgb8();

    let summer = path("summer.png");
    let output = grove(&[
        "render".to_owned(),
        "--preset".to_owned(),
        "oak".to_owned(),
        "--season".to_owned(),
        "summer".to_owned(),
        "--size".to_owned(),
        "240x180".to_owned(),
        "--out".to_owned(),
        summer.clone(),
    ]);
    assert!(output.status.success());
    let summer_image = image::open(&summer).expect("summer png").to_rgb8();
    assert_ne!(autumn_image.as_raw(), summer_image.as_raw());

    let winter = path("winter.png");
    let output = grove(&[
        "render".to_owned(),
        "--preset".to_owned(),
        "oak".to_owned(),
        "--season".to_owned(),
        "winter".to_owned(),
        "--size".to_owned(),
        "240x180".to_owned(),
        "--out".to_owned(),
        winter.clone(),
    ]);
    assert!(output.status.success());
    let winter_image = image::open(&winter).expect("winter png").to_rgb8();
    assert!(bright_pixels(&winter_image) > bright_pixels(&summer_image));

    // Invalid values fail with a clear line.
    let output = grove(&[
        "render".to_owned(),
        "--preset".to_owned(),
        "oak".to_owned(),
        "--season".to_owned(),
        "monsoon".to_owned(),
        "--out".to_owned(),
        path("bad.png"),
    ]);
    assert!(!output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("Cannot read --season"),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let output = grove(&[
        "render".to_owned(),
        "--preset".to_owned(),
        "oak".to_owned(),
        "--season".to_owned(),
        "winter".to_owned(),
        "--season-amount".to_owned(),
        "1.5".to_owned(),
        "--out".to_owned(),
        path("bad2.png"),
    ]);
    assert!(!output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("--season-amount"),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );

    // `grove new` saves the season fields in the scene.
    let scene_path = path("winter_scene.json");
    let output = grove(&[
        "new".to_owned(),
        "--preset".to_owned(),
        "oak".to_owned(),
        "--season".to_owned(),
        "winter".to_owned(),
        "--season-amount".to_owned(),
        "0.5".to_owned(),
        "--out".to_owned(),
        scene_path.clone(),
    ]);
    assert!(
        output.status.success(),
        "new failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let scene = grove::scene::load_scene(Path::new(&scene_path)).expect("load scene");
    assert_eq!(scene.season, Season::Winter);
    assert_eq!(scene.season_amount, 0.5);
}

#[test]
fn gpu_seasons_use_the_real_renderer() {
    let base = base_materials();
    let frames = match gpu::render_seasons(&params(), &base, 1.0, [160, 190]) {
        Ok(frames) => frames,
        Err(error) if gpu::is_no_adapter(&error) => return,
        Err(error) => panic!("render seasons: {error}"),
    };
    assert_eq!(frames.len(), 4);
    for (season, image) in &frames {
        assert_eq!(image.dimensions(), (160, 190), "{} size", season.label());
        // Not a flat swatch: a real render has many different pixels.
        let unique: std::collections::BTreeSet<[u8; 4]> = image.pixels().map(|p| p.0).collect();
        assert!(unique.len() > 40, "{} looks flat", season.label());
    }
    for i in 0..frames.len() {
        for j in (i + 1)..frames.len() {
            assert_ne!(
                frames[i].1.as_raw(),
                frames[j].1.as_raw(),
                "{} and {} are identical",
                frames[i].0.label(),
                frames[j].0.label()
            );
        }
    }
    let summer = &frames
        .iter()
        .find(|(s, _)| *s == Season::Summer)
        .expect("summer")
        .1;
    let winter = &frames
        .iter()
        .find(|(s, _)| *s == Season::Winter)
        .expect("winter")
        .1;
    let white = |image: &RgbaImage| {
        image
            .pixels()
            .filter(|p| p[0] > 170 && p[1] > 170 && p[2] > 170)
            .count()
    };
    assert!(
        white(winter) > white(summer),
        "winter snow should add white pixels: {} vs {}",
        white(winter),
        white(summer)
    );
}

#[test]
fn season_window_uses_the_real_renderer_and_season_state_round_trips() {
    let options = grove::ui_render::RenderOptions {
        width: 1280,
        height: 800,
        preset: "oak".to_owned(),
        theme: ThemeMode::Dark,
        season: Some(Season::Autumn),
        season_amount: Some(0.65),
        season_window: true,
        ..Default::default()
    };
    let rendered = match grove::ui_render::render(&options) {
        Ok(rendered) => rendered,
        Err(error) if gpu::is_no_adapter(&error) => return,
        Err(error) => panic!("render the Season window: {error}"),
    };
    assert_eq!(rendered.season_previews.len(), 4);
    let labels: Vec<Season> = rendered.season_previews.iter().map(|(s, _)| *s).collect();
    assert_eq!(labels, Season::ALL.to_vec());
    for (season, image) in &rendered.season_previews {
        let unique: std::collections::BTreeSet<[u8; 4]> = image.pixels().map(|p| p.0).collect();
        assert!(unique.len() > 40, "{} preview looks flat", season.label());
    }
    for i in 0..4 {
        for j in (i + 1)..4 {
            assert_ne!(
                rendered.season_previews[i].1.as_raw(),
                rendered.season_previews[j].1.as_raw(),
                "{} and {} previews are identical",
                labels[i].label(),
                labels[j].label()
            );
        }
    }

    // The app state keeps base colours, applies the season over them, and
    // saves and reloads the same season without double tinting.
    let render_state = match gpu::headless_render_state() {
        Ok(state) => state,
        Err(error) if gpu::is_no_adapter(&error) => return,
        Err(error) => panic!("headless GPU: {error}"),
    };
    let mut state = AppState::new(
        render_state,
        grove::app::UiOptions {
            preset: Some("oak".to_owned()),
            lod_count: 2,
            theme: ThemeMode::Dark,
            leaf_texture: Some("assets/textures/leaf.png".to_owned()),
            file_path: "season-test.json".to_owned(),
            wind_strength: 0.0,
        },
    )
    .expect("app state");
    let summer_leaf = state.materials().leaf_color;
    let summer_density = state.params().leaf_density;
    state.set_season(Season::Autumn);
    state.set_season_amount(0.5);
    assert_eq!(state.season(), Season::Autumn);
    assert!((state.season_amount() - 0.5).abs() < 1e-6);
    let blended_leaf = state.materials().leaf_color;
    assert_ne!(blended_leaf, summer_leaf);
    let blended_density = state.params().leaf_density;
    assert!(blended_density < summer_density);
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("state.json");
    state.save_scene_to(&path).expect("save scene from the app");
    let saved_text = std::fs::read_to_string(&path).expect("saved scene text");
    let saved = SceneFile::from_json(&saved_text).expect("saved scene parses");
    assert_eq!(saved.season, Season::Autumn);
    assert_eq!(saved.season_amount, 0.5);
    assert_eq!(
        saved.materials.leaf_color, summer_leaf,
        "base colour saved, not the tinted one"
    );
    assert!((saved.params.leaf_density - summer_density).abs() < 1e-5);

    let mut reopened = AppState::new(
        gpu::headless_render_state().expect("second headless GPU"),
        grove::app::UiOptions {
            preset: Some("oak".to_owned()),
            lod_count: 2,
            theme: ThemeMode::Dark,
            leaf_texture: Some("assets/textures/leaf.png".to_owned()),
            file_path: "season-test.json".to_owned(),
            wind_strength: 0.0,
        },
    )
    .expect("second app state");
    reopened.open_scene_from(&path).expect("reopen saved scene");
    assert_eq!(reopened.season(), Season::Autumn);
    assert!((reopened.season_amount() - 0.5).abs() < 1e-6);
    for (channel, expected) in blended_leaf.iter().enumerate() {
        assert!(
            (reopened.materials().leaf_color[channel] - expected).abs() < 1e-4,
            "reopened season must match the saved one without double tinting"
        );
    }
    assert!((reopened.params().leaf_density - blended_density).abs() < 1e-4);
}
