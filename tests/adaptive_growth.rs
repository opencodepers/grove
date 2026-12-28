//! Adaptive growth: the environment and the neighbours scale how fast a tree
//! grows for its age. A tree on a steep, dark, crowded slope grows slower, so
//! two trees of the same age can look different.

use grove::export::forest::forest_json_text_with;
use grove::mesh::TreeMesh;
use grove::model::{Materials, TreeParams, Wind};
use grove::scene::SceneFile;
use grove::tree::ecosystem::Ecosystem;
use grove::tree::environment::{Environment, TerrainSource};
use grove::tree::forest::{ForestParams, ForestScene, ForestTree, ForestVariation};
use grove::tree::generator;
use grove::tree::growth::{
    SiteClimate, adaptive_age_to_stage, age_to_stage, single_site_growth_speed, site_growth_speed,
    stage_params,
};
use serde_json::Value;

fn base_params() -> TreeParams {
    TreeParams {
        branch_count: 6,
        children_per_split: 2,
        levels: 3,
        leaf_density: 0.8,
        radial_segments: 4,
        segments_per_branch: 2,
        leaf_count_per_meter: 24.0,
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

/// Hilly terrain with a strong sun from the side, so some slopes are steep
/// and dark while other spots are flat and sunlit.
fn hill_env() -> Environment {
    Environment {
        on: true,
        terrain: TerrainSource::Procedural,
        height_scale: 12.0,
        wavelength: 18.0,
        slope_limit: 30.0,
        light_on: true,
        light_strength: 1.0,
        sun_azimuth: 70.0,
        sun_elevation: 35.0,
        ..Environment::default()
    }
}

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-4
}

#[test]
fn site_factors_each_slow_growth_and_neutral_is_one() {
    let neutral = SiteClimate::default();
    assert!(neutral.is_neutral());
    assert!(
        close(site_growth_speed(&neutral), 1.0),
        "a flat, sunny, open site grows at full speed"
    );

    // Slope: at the slope limit growth is about half; steeper is slower.
    let limit = SiteClimate {
        slope_degrees: 38.0,
        ..neutral
    };
    let steep = SiteClimate {
        slope_degrees: 70.0,
        ..neutral
    };
    let limit_speed = site_growth_speed(&limit);
    let steep_speed = site_growth_speed(&steep);
    assert!(
        limit_speed > 0.3 && limit_speed < 0.6,
        "at the slope limit growth is about half: {limit_speed}"
    );
    assert!(
        steep_speed < limit_speed && steep_speed >= 0.1,
        "a steeper slope is slower: {steep_speed} vs {limit_speed}"
    );
    // A zero slope limit turns the slope test off.
    let no_limit = SiteClimate {
        slope_degrees: 80.0,
        slope_limit: 0.0,
        ..neutral
    };
    assert!(close(site_growth_speed(&no_limit), 1.0));

    // Sun: no sun is slower than half sun, which is slower than full sun.
    let no_sun = SiteClimate {
        sun: 0.0,
        ..neutral
    };
    let half_sun = SiteClimate {
        sun: 0.5,
        ..neutral
    };
    assert!(site_growth_speed(&no_sun) < site_growth_speed(&half_sun));
    assert!(site_growth_speed(&half_sun) < 1.0);
    assert!(site_growth_speed(&no_sun) > 0.6);

    // Shade from larger neighbours.
    let shaded = SiteClimate {
        shade: 1.0,
        ..neutral
    };
    let shaded_speed = site_growth_speed(&shaded);
    assert!(
        shaded_speed < 0.6 && shaded_speed > 0.5,
        "full canopy shade is about half speed: {shaded_speed}"
    );

    // Moisture: 0.6 is best; dry soil slows more than wet soil.
    let dry = SiteClimate {
        moisture: 0.0,
        ..neutral
    };
    let wet = SiteClimate {
        moisture: 1.0,
        ..neutral
    };
    let dry_speed = site_growth_speed(&dry);
    let wet_speed = site_growth_speed(&wet);
    assert!(dry_speed < 0.6, "dry soil is slow: {dry_speed}");
    assert!(
        wet_speed < 0.8 && wet_speed > dry_speed,
        "wet soil is slow: {wet_speed}"
    );

    // Crowding from neighbours.
    let crowded = SiteClimate {
        crowding: 1.0,
        ..neutral
    };
    let crowded_speed = site_growth_speed(&crowded);
    assert!(
        crowded_speed < 0.7 && crowded_speed > 0.5,
        "a crowded site is slower: {crowded_speed}"
    );

    // Every bad factor together is slow, but never zero or faster than 1.
    let worst = SiteClimate {
        slope_degrees: 90.0,
        sun: 0.0,
        shade: 1.0,
        moisture: 0.0,
        crowding: 1.0,
        ..neutral
    };
    let worst_speed = site_growth_speed(&worst);
    assert!(
        (0.1..0.2).contains(&worst_speed),
        "the poorest site is slow but not zero: {worst_speed}"
    );
    // Non-finite values fall back to neutral, not NaN.
    let nan = SiteClimate {
        slope_degrees: f32::NAN,
        sun: f32::NAN,
        moisture: f32::NAN,
        ..neutral
    };
    assert!(close(site_growth_speed(&nan), 1.0));

    // The stage follows the age scaled by the speed, so the same age looks
    // younger on a slower site.
    assert_eq!(
        adaptive_age_to_stage(150.0, 400.0, 1.0, 1.0),
        age_to_stage(150.0, 400.0, 1.0)
    );
    assert_eq!(
        adaptive_age_to_stage(150.0, 400.0, 1.0, 0.5),
        age_to_stage(75.0, 400.0, 1.0)
    );
    assert!(
        adaptive_age_to_stage(150.0, 400.0, 1.0, 0.5) != age_to_stage(150.0, 400.0, 1.0),
        "half speed gives a different look at the same age"
    );
    assert_eq!(
        adaptive_age_to_stage(150.0, 400.0, 1.0, f32::NAN),
        age_to_stage(150.0, 400.0, 1.0),
        "a non-finite speed falls back to full speed"
    );
}

#[test]
fn single_tree_environment_changes_growth_for_the_same_age() {
    let params = base_params();
    let materials = base_materials();
    let env = hill_env();
    // Environment off: speed is 1 and the place makes no difference.
    let off = Environment {
        on: false,
        ..env.clone()
    };
    assert_eq!(single_site_growth_speed(&off, params.seed, [0.0, 0.0]), 1.0);
    assert_eq!(
        single_site_growth_speed(&off, params.seed, [12.5, -7.5]),
        1.0
    );

    // Find a good sunlit place and a steep dark place on the same hills.
    let mut best = (0.0f32, [0.0f32; 2]);
    let mut worst = (1.0f32, [0.0f32; 2]);
    for ix in -12..=12 {
        for iz in -12..=12 {
            let place = [ix as f32 * 2.5, iz as f32 * 2.5];
            let speed = single_site_growth_speed(&env, params.seed, place);
            if speed > best.0 {
                best = (speed, place);
            }
            if speed < worst.0 {
                worst = (speed, place);
            }
        }
    }
    assert!(
        best.0 > 0.85,
        "a flat sunlit spot grows at nearly full speed: {best:?}"
    );
    assert!(
        worst.0 < 0.6,
        "a steep dark slope grows much slower: {worst:?}"
    );

    let scene_at = |place: [f32; 2], environment: Environment| -> SceneFile {
        let mut scene = SceneFile::new(params.clone(), materials.clone(), Wind::default(), 2, 1.0);
        scene.params.place = place;
        scene.params.environment = environment.clone();
        scene.lifespan = 400.0;
        scene.growth_rate = 1.0;
        scene.age = Some(150.0);
        scene
    };
    let sunlit = scene_at(best.1, env.clone());
    let dark = scene_at(worst.1, env.clone());
    // Same species, same age, same life settings: only the place differs.
    assert_eq!(sunlit.age, Some(150.0));
    assert_eq!(dark.age, Some(150.0));
    let good = sunlit.effective_stage();
    let slow = dark.effective_stage();
    assert_eq!(
        good,
        adaptive_age_to_stage(150.0, 400.0, 1.0, best.0),
        "a flat sunlit site grows at its near-full site speed"
    );
    assert_eq!(
        slow,
        adaptive_age_to_stage(150.0, 400.0, 1.0, worst.0),
        "the dark slope tree follows its slower speed"
    );
    assert!(
        slow.0.index() < good.0.index() || (slow.0 == good.0 && slow.1 < good.1 - 0.1),
        "the dark slope tree looks younger at age 150: {slow:?} vs {good:?}"
    );
    // The real generator: the two trees of the same age have different shapes.
    let look = |scene: &SceneFile| -> TreeMesh {
        let (stage, blend) = scene.effective_stage();
        generator::generate_level(&stage_params(&scene.params, stage, blend), 0, 1.0)
    };
    let good_mesh = look(&sunlit);
    let dark_mesh = look(&dark);
    assert_ne!(
        good_mesh, dark_mesh,
        "two trees of the same age on different sites look different"
    );
    let height = |mesh: &TreeMesh| mesh.bounds.size().y;
    assert!(
        height(&good_mesh) > height(&dark_mesh) * 1.05,
        "the sunlit tree is taller at the same age: {} vs {}",
        height(&good_mesh),
        height(&dark_mesh)
    );

    // Environment off: both places grow the same tree.
    let plain_good = scene_at(best.1, off.clone());
    let plain_dark = scene_at(worst.1, off.clone());
    assert_eq!(
        plain_good.effective_stage(),
        age_to_stage(150.0, 400.0, 1.0)
    );
    assert_eq!(
        plain_dark.effective_stage(),
        age_to_stage(150.0, 400.0, 1.0)
    );
    assert_eq!(look(&plain_good), look(&plain_dark));
    assert_eq!(single_site_growth_speed(&off, params.seed, worst.1), 1.0);

    // Light off: the slope still slows the dark place, and without the sun
    // shading a spot in the lee of a slope, that spot grows a little faster
    // than before.
    let no_light = Environment {
        light_on: false,
        ..env.clone()
    };
    let slope_only = single_site_growth_speed(&no_light, params.seed, worst.1);
    assert!(
        slope_only >= worst.0 && slope_only < 0.7,
        "without light the steep slope is still slow: {slope_only} vs {}",
        worst.0
    );
    let unshaded = (-12..=12).any(|ix| {
        (-12..=12).any(|iz| {
            let place = [ix as f32 * 2.5, iz as f32 * 2.5];
            single_site_growth_speed(&no_light, params.seed, place)
                > single_site_growth_speed(&env, params.seed, place) + 0.02
        })
    });
    assert!(unshaded, "turning the light off speeds up a shaded spot");
    // A flat terrain with the environment on leaves the slope test quiet; the
    // sun on flat ground is full, so the speed is 1.
    let flat = Environment {
        terrain: TerrainSource::Flat,
        ..env.clone()
    };
    assert!(close(
        single_site_growth_speed(&flat, params.seed, worst.1),
        1.0
    ));
    // Age, lifespan, growth rate and environment save and reload. The place
    // is runtime only and the single tree reloads at the origin, so its stage
    // follows the site speed at the origin.
    let scene_text = sunlit.to_json().expect("scene json");
    let reloaded = SceneFile::from_json(&scene_text).expect("reloaded scene");
    assert_eq!(reloaded.age, Some(150.0));
    assert_eq!(reloaded.lifespan, 400.0);
    assert_eq!(reloaded.growth_rate, 1.0);
    assert_eq!(reloaded.params.environment, env);
    assert_eq!(reloaded.params.place, [0.0, 0.0]);
    assert_eq!(
        reloaded.effective_stage(),
        adaptive_age_to_stage(
            150.0,
            400.0,
            1.0,
            single_site_growth_speed(&env, params.seed, [0.0, 0.0])
        )
    );
}

#[test]
fn forest_environment_and_crowding_scale_growth_speed_per_tree() {
    let params = base_params();
    let materials = base_materials();
    let env = hill_env();
    let forest = ForestParams {
        count: 40,
        width: 36.0,
        depth: 36.0,
        seed: 77,
        spacing: 0.0,
        lifespan: 400.0,
        growth_rate: 1.0,
        age: Some(150.0),
        age_spread: None,
        stage_spread: 0.0,
        environment: env.clone(),
        ..ForestParams::default()
    };
    let build = |settings: &ForestParams| {
        ForestScene::build_export_at_with_variation_and_materials(
            &params,
            &materials,
            settings,
            &ForestVariation::default(),
            1.0,
            0,
        )
    };
    let built = build(&forest);
    assert_eq!(built.trees.len(), 40);
    assert!(
        built.trees.iter().all(|tree| tree.age == Some(150.0)),
        "every tree has the same age"
    );
    let speeds: Vec<f32> = built.trees.iter().map(|tree| tree.growth_speed).collect();
    assert!(
        speeds.iter().all(|speed| (0.1..=1.0).contains(speed)),
        "every speed is in range: {speeds:?}"
    );
    let lowest = speeds.iter().copied().fold(f32::INFINITY, f32::min);
    let highest = speeds.iter().copied().fold(0.0f32, f32::max);
    assert!(
        highest > 0.8,
        "some sites are good: {highest} in {speeds:?}"
    );
    assert!(lowest < 0.75, "some sites are slow: {lowest} in {speeds:?}");
    assert!(
        highest - lowest > 0.2,
        "one age gives a spread of growth speeds: {lowest} to {highest}"
    );
    // Every tree's stage and blend follow its own age and site speed.
    for tree in &built.trees {
        let age = tree.age.expect("aged tree");
        if close(tree.growth_speed, 1.0) {
            let expected = age_to_stage(age, 400.0, 1.0);
            assert_eq!((tree.stage, tree.stage_blend), expected);
        } else {
            let expected = adaptive_age_to_stage(age, 400.0, 1.0, tree.growth_speed);
            assert_eq!(
                tree.stage, expected.0,
                "tree stage follows its site speed {}",
                tree.growth_speed
            );
            assert!(
                close(tree.stage_blend, expected.1),
                "tree blend follows its site speed {}",
                tree.growth_speed
            );
        }
    }
    // Same age, different sites: the meshes differ and the slower tree is shorter.
    let height = |tree: &ForestTree| tree.mesh.bounds.size().y;
    let fastest = built
        .trees
        .iter()
        .max_by(|a, b| a.growth_speed.total_cmp(&b.growth_speed))
        .expect("a fastest tree");
    let slowest = built
        .trees
        .iter()
        .min_by(|a, b| a.growth_speed.total_cmp(&b.growth_speed))
        .expect("a slowest tree");
    assert!(!close(fastest.growth_speed, slowest.growth_speed));
    assert_ne!(fastest.mesh, slowest.mesh);
    assert!(
        height(fastest) > height(slowest) * 1.05,
        "the tree on the better site is taller at the same age: {} vs {}",
        height(fastest),
        height(slowest)
    );
    // Same seed: the same speeds and stages.
    let again = build(&forest);
    let again_speeds: Vec<f32> = again.trees.iter().map(|tree| tree.growth_speed).collect();
    assert_eq!(speeds, again_speeds, "the same seed gives the same sites");
    for (a, b) in built.trees.iter().zip(&again.trees) {
        assert_eq!(a.stage, b.stage);
        assert_eq!(a.mesh, b.mesh);
    }

    // Environment and ecosystem off: every speed is 1 and every tree is the
    // plain tree of its age, exactly as before.
    let plain = ForestParams {
        environment: Environment::default(),
        ecosystem: Ecosystem::default(),
        ..forest.clone()
    };
    let plain_scene = build(&plain);
    let plain_age = age_to_stage(150.0, 400.0, 1.0);
    for tree in &plain_scene.trees {
        assert!(close(tree.growth_speed, 1.0), "no environment, speed 1");
        assert_eq!(tree.stage, plain_age.0);
        assert!(close(tree.stage_blend, plain_age.1));
    }
    let plain_text = forest_json_text_with(&plain, &plain_scene.trees).expect("plain json");
    assert!(
        !plain_text.contains("growth_speed"),
        "unchanged forests write no growth_speed"
    );

    // forest.json carries growth_speed only where the site changed it.
    let text = forest_json_text_with(&forest, &built.trees).expect("forest json");
    let value: Value = serde_json::from_str(&text).expect("json");
    for (index, tree) in built.trees.iter().enumerate() {
        let entry = &value["trees"][index];
        if (tree.growth_speed - 1.0).abs() > 1e-3 {
            let saved = entry["growth_speed"]
                .as_f64()
                .expect("growth_speed in forest.json") as f32;
            assert!(close(saved, tree.growth_speed));
        } else {
            assert!(entry.get("growth_speed").is_none());
        }
    }

    // Ecosystem on: ground moisture and competition change the speeds again.
    let eco = ForestParams {
        ecosystem: Ecosystem {
            on: true,
            ..Ecosystem::default()
        },
        ..forest.clone()
    };
    let eco_scene = build(&eco);
    let eco_speeds: Vec<f32> = eco_scene
        .trees
        .iter()
        .map(|tree| tree.growth_speed)
        .collect();
    assert_ne!(
        speeds, eco_speeds,
        "moisture and competition change growth speed"
    );
    assert!(
        eco_speeds.iter().any(|speed| *speed < 0.85),
        "crowding or off-optimum soil slows some trees: {eco_speeds:?}"
    );

    // A denser stand has more crowding, so the same age grows slower.
    let dense = ForestParams {
        count: 120,
        ..forest.clone()
    };
    let dense_scene = build(&dense);
    assert_eq!(dense_scene.trees.len(), 120);
    let average = |scene: &ForestScene| {
        scene
            .trees
            .iter()
            .map(|tree| tree.growth_speed)
            .sum::<f32>()
            / scene.trees.len() as f32
    };
    assert!(
        average(&dense_scene) < average(&built),
        "crowding slows a dense stand: {} vs {}",
        average(&dense_scene),
        average(&built)
    );

    // Age spread and environment together: the stand mixes ages, and same-age
    // neighbours still differ by site.
    let mixed = ForestParams {
        age_spread: Some([20.0, 350.0]),
        ..forest.clone()
    };
    let mixed_scene = build(&mixed);
    let mixed_ages: Vec<f32> = mixed_scene
        .trees
        .iter()
        .map(|tree| tree.age.expect("aged tree"))
        .collect();
    assert!(mixed_ages.iter().any(|age| *age < 100.0));
    assert!(mixed_ages.iter().any(|age| *age > 250.0));
    for tree in &mixed_scene.trees {
        let age = tree.age.expect("aged tree");
        let expected = adaptive_age_to_stage(age, 400.0, 1.0, tree.growth_speed);
        assert_eq!(tree.stage, expected.0);
        assert!(close(tree.stage_blend, expected.1));
    }
}

#[test]
fn temperature_and_soil_slow_growth() {
    use grove::tree::environment::{Environment, SurfaceKind};
    let neutral = SiteClimate::default();
    assert!(neutral.is_neutral());
    assert!(
        close(site_growth_speed(&neutral), 1.0),
        "15 C on soil is the neutral site"
    );
    assert!(
        SiteClimate {
            temperature: 15.0,
            soil: SurfaceKind::Soil,
            ..neutral
        }
        .is_neutral()
    );
    assert!(
        !(SiteClimate {
            temperature: 0.0,
            ..neutral
        })
        .is_neutral()
    );
    assert!(
        !(SiteClimate {
            soil: SurfaceKind::Sand,
            ..neutral
        })
        .is_neutral()
    );

    // Temperature: cold slows faster than heat, and both have a floor.
    let speed_at = |temperature: f32| {
        site_growth_speed(&SiteClimate {
            temperature,
            ..neutral
        })
    };
    let cold0 = speed_at(0.0);
    let cold_minus10 = speed_at(-10.0);
    let hot30 = speed_at(30.0);
    let hot40 = speed_at(40.0);
    assert!(
        close(cold0, 1.0 - 0.024 * 15.0),
        "0 C slows growth to about two thirds: {cold0}"
    );
    assert!(
        close(cold_minus10, 0.40),
        "-10 C slows growth to 40%: {cold_minus10}"
    );
    assert!(
        close(hot30, 1.0 - 0.015 * 15.0),
        "30 C slows growth to about three quarters: {hot30}"
    );
    assert!(
        close(hot40, 1.0 - 0.015 * 25.0),
        "40 C slows growth to about five eighths: {hot40}"
    );
    assert!(
        cold0 < hot30 && cold_minus10 < hot40,
        "cold slows more than mild heat: {cold0}/{hot30}, {cold_minus10}/{hot40}"
    );
    assert!(
        cold0 < 1.0 && hot30 < 1.0 && hot30 > 0.6 && cold0 > 0.6,
        "mild cold and mild heat stay slow but usable: {cold0}, {hot30}"
    );
    assert!(close(speed_at(-40.0), 0.25), "cold clamps at 25%");
    assert!(close(speed_at(60.0), 0.55), "heat clamps at 55%");
    assert!(speed_at(-40.0) > 0.0 && speed_at(60.0) > 0.0);

    // Soil type: soil is best, then sand, rock and snow.
    let soil_speed = |soil: SurfaceKind| site_growth_speed(&SiteClimate { soil, ..neutral });
    let sand = soil_speed(SurfaceKind::Sand);
    let rock = soil_speed(SurfaceKind::Rock);
    let snow = soil_speed(SurfaceKind::Snow);
    assert!(close(sand, 0.72), "sand holds less water: {sand}");
    assert!(close(rock, 0.55), "rock is thin ground: {rock}");
    assert!(close(snow, 0.45), "snow is frozen ground: {snow}");
    assert!(
        close(soil_speed(SurfaceKind::Soil), 1.0) && 1.0 > sand && sand > rock && rock > snow,
        "soil > sand > rock > snow"
    );

    // Temperature and soil stack with the other factors but never reach zero.
    let worst = SiteClimate {
        slope_degrees: 90.0,
        sun: 0.0,
        shade: 1.0,
        moisture: 0.0,
        crowding: 1.0,
        temperature: -30.0,
        soil: SurfaceKind::Snow,
        ..neutral
    };
    let worst_speed = site_growth_speed(&worst);
    assert!(
        (0.1..0.25).contains(&worst_speed),
        "the poorest cold site stays slow but not zero: {worst_speed}"
    );
    // Non-finite values fall back to neutral, not NaN.
    let nan = SiteClimate {
        temperature: f32::NAN,
        ..neutral
    };
    assert!(close(site_growth_speed(&nan), 1.0));

    // Single tree: a cold site and a sand, rock or snow surface slow growth
    // even on flat, sunny ground with no slope.
    let params = base_params();
    let flat = Environment {
        on: true,
        terrain: TerrainSource::Flat,
        light_on: true,
        light_strength: 1.0,
        ..Environment::default()
    };
    assert!(
        close(
            single_site_growth_speed(&flat, params.seed, [0.0, 0.0]),
            1.0
        ),
        "flat sunny ground at 15 C on soil is 1"
    );
    let cold_flat = Environment {
        temperature: 0.0,
        ..flat.clone()
    };
    assert!(close(
        single_site_growth_speed(&cold_flat, params.seed, [0.0, 0.0]),
        1.0 - 0.024 * 15.0
    ));
    let hot_flat = Environment {
        temperature: 35.0,
        ..flat.clone()
    };
    assert!(close(
        single_site_growth_speed(&hot_flat, params.seed, [0.0, 0.0]),
        1.0 - 0.015 * 20.0
    ));
    for (surface, factor) in [
        (SurfaceKind::Sand, 0.72),
        (SurfaceKind::Rock, 0.55),
        (SurfaceKind::Snow, 0.45),
    ] {
        let typed = Environment {
            surface,
            ..flat.clone()
        };
        let speed = single_site_growth_speed(&typed, params.seed, [0.0, 0.0]);
        assert!(
            close(speed, factor),
            "{surface:?} ground grows at {factor}: {speed}"
        );
    }
    // Off, temperature and soil make no difference.
    let off = Environment {
        on: false,
        temperature: -10.0,
        surface: SurfaceKind::Snow,
        ..flat.clone()
    };
    assert_eq!(single_site_growth_speed(&off, params.seed, [0.0, 0.0]), 1.0);

    // Real generator: the same tree at the same age grows shorter in cold or
    // on sand than on warm soil.
    let look_height = |environment: &Environment| -> f32 {
        let mut scene = SceneFile::new(params.clone(), base_materials(), Wind::default(), 2, 1.0);
        scene.params.environment = environment.clone();
        scene.lifespan = 400.0;
        scene.growth_rate = 1.0;
        scene.age = Some(150.0);
        let (stage, blend) = scene.effective_stage();
        let mesh = generator::generate_level(&stage_params(&scene.params, stage, blend), 0, 1.0);
        mesh.bounds.size().y
    };
    let plain_height = look_height(&flat);
    let cold_height = look_height(&cold_flat);
    let sand_env = Environment {
        surface: SurfaceKind::Sand,
        ..flat.clone()
    };
    let sand_height = look_height(&sand_env);
    assert!(
        cold_height < plain_height && cold_height < sand_height,
        "cold gives a shorter tree at the same age than mild soil or mild sand: {cold_height} vs {plain_height} / {sand_height}"
    );

    // Forest: cold air and poor soil slow every tree; with the environment off
    // the speed stays 1 whatever the temperature and surface say.
    let materials = base_materials();
    let base_forest = ForestParams {
        count: 1,
        width: 20.0,
        depth: 20.0,
        seed: 5,
        spacing: 0.0,
        lifespan: 400.0,
        growth_rate: 1.0,
        age: Some(150.0),
        age_spread: None,
        stage_spread: 0.0,
        environment: Environment::default(),
        ..ForestParams::default()
    };
    let build = |settings: &ForestParams| {
        ForestScene::build_export_at_with_variation_and_materials(
            &params,
            &materials,
            settings,
            &ForestVariation::default(),
            1.0,
            0,
        )
    };
    let plain_forest = build(&base_forest);
    assert!(
        plain_forest
            .trees
            .iter()
            .all(|tree| close(tree.growth_speed, 1.0))
    );
    let site = |temperature: f32, surface: SurfaceKind| {
        build(&ForestParams {
            environment: Environment {
                on: true,
                terrain: TerrainSource::Flat,
                light_on: false,
                surface,
                temperature,
                ..Environment::default()
            },
            ..base_forest.clone()
        })
        .trees[0]
            .growth_speed
    };
    let cold_sand = site(0.0, SurfaceKind::Sand);
    let expected = (1.0 - 0.024 * 15.0) * 0.72;
    assert!(
        close(cold_sand, expected),
        "a cold flat sand site combines both factors: {cold_sand} vs {expected}"
    );
    assert!(close(
        site(0.0, SurfaceKind::Snow),
        (1.0 - 0.024 * 15.0) * 0.45
    ));
    assert!(close(site(35.0, SurfaceKind::Soil), 1.0 - 0.015 * 20.0));
    assert!(
        close(site(15.0, SurfaceKind::Soil), 1.0),
        "a flat mild soil site is back to 1"
    );
    let off_forest = ForestParams {
        environment: Environment {
            on: false,
            temperature: -10.0,
            surface: SurfaceKind::Snow,
            ..Environment::default()
        },
        ..base_forest.clone()
    };
    assert!(close(build(&off_forest).trees[0].growth_speed, 1.0));
}
