//! Ecosystems and natural distribution: exclusion areas, slope limit,
//! elevation bands, moisture map, distribution mask, species preferences,
//! competition spacing, canopy layers, saves, CLI and MCP.

use glam::Vec3;
use grove::model::TreeParams;
use grove::presets;
use grove::tree::ecosystem::{
    CanopyLayer, Ecosystem, EcosystemField, Exclusion, NEUTRAL_ELEVATION, NEUTRAL_MOISTURE,
    NEUTRAL_SLOPE, layer_height_bounds, prefs_are_neutral, thin_competition,
};
use grove::tree::forest::{ForestCamera, ForestParams, ForestScene, ForestSpecies, instances};
use grove::tree::terrain::GroundKind;
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

fn tree_params() -> TreeParams {
    let mut params = presets::find_builtin("oak").expect("oak preset").params;
    params.branch_count = 5;
    params.levels = 2;
    params.segments_per_branch = 3;
    params.radial_segments = 5;
    params.leaf_density = 0.2;
    params
}

fn species(name: &str) -> ForestSpecies {
    ForestSpecies::from_definition(
        grove::species::SpeciesFile::from_plant(name, &tree_params(), &Default::default()),
        1.0,
    )
}

/// A flat forest with no spacing and no clusters: trees land on a jittered
/// grid across `width` by `depth`.
fn flat_forest(width: f32, depth: f32, count: u32) -> ForestParams {
    ForestParams {
        placement: grove::tree::forest::ScatterMode::Count,
        count,
        width,
        depth,
        seed: 5,
        spacing: 0.0,
        cluster_strength: 0.0,
        jitter: 0.6,
        ground: GroundKind::Flat,
        ..ForestParams::default()
    }
}

/// A forest on the heightfield ground so the ecosystem has hills to read.
fn hill_forest(width: f32, depth: f32, count: u32) -> ForestParams {
    let mut forest = flat_forest(width, depth, count);
    forest.ground = GroundKind::Heightfield;
    forest.hill_height = 10.0;
    forest.hill_scale = 14.0;
    forest
}

/// Write a greyscale PNG whose left half has `left` and right half `right`
/// (0 to 1), in the folder and with the name given.
fn write_split_map(dir: &Path, name: &str, left: f32, right: f32) -> String {
    let path = dir.join(name);
    let image = image::GrayImage::from_fn(16, 16, |x, _| {
        let value = if x < 8 { left } else { right };
        image::Luma([(value.clamp(0.0, 1.0) * 255.0).round() as u8])
    });
    image.save(&path).expect("save map png");
    path.to_string_lossy().into_owned()
}

#[test]
fn the_neutral_ecosystem_keeps_the_old_scatter() {
    let neutral = Ecosystem::default();
    assert!(!neutral.on);
    assert!(neutral.is_neutral());
    assert_eq!(NEUTRAL_ELEVATION, [-1000.0, 1000.0]);
    assert_eq!(NEUTRAL_SLOPE, [0.0, 90.0]);
    assert_eq!(NEUTRAL_MOISTURE, [0.0, 1.0]);
    assert!(prefs_are_neutral(
        NEUTRAL_ELEVATION,
        NEUTRAL_SLOPE,
        NEUTRAL_MOISTURE
    ));
    let entry = ForestSpecies::default();
    assert!(prefs_are_neutral(
        entry.elevation_range,
        entry.slope_range,
        entry.moisture_range
    ));

    // A forest with the default ecosystem, and one with an explicit all-open
    // ecosystem that is switched on, scatter the exact same trees.
    let plain = flat_forest(30.0, 30.0, 60);
    let mut open = plain.clone();
    open.ecosystem = Ecosystem {
        on: true,
        ..Ecosystem::default()
    };
    assert!(!EcosystemField::from_forest(&plain).is_active());
    assert!(!EcosystemField::from_forest(&open).is_active());
    assert_eq!(instances(&plain), instances(&open));

    // Old files without the blocks load neutral.
    let mut forest_value = serde_json::to_value(&plain).expect("forest json");
    forest_value.as_object_mut().unwrap().remove("ecosystem");
    let loaded: ForestParams = serde_json::from_value(forest_value).expect("old forest");
    assert_eq!(loaded.ecosystem, Ecosystem::default());
    let entry_value = serde_json::to_value(&entry).expect("species json");
    let loaded_entry: ForestSpecies = serde_json::from_value(entry_value).expect("old species");
    assert!(prefs_are_neutral(
        loaded_entry.elevation_range,
        loaded_entry.slope_range,
        loaded_entry.moisture_range
    ));

    // No species preference changes the plain scatter either.
    let mut with_neutral_species = plain.clone();
    with_neutral_species.species = vec![species("Oak A"), species("Oak B")];
    assert!(!EcosystemField::from_forest(&with_neutral_species).is_active());
    let count = instances(&with_neutral_species).len();
    assert_eq!(count, instances(&plain).len());
}

#[test]
fn trees_never_land_inside_exclusion_areas() {
    let mut forest = flat_forest(44.0, 44.0, 160);
    forest.ecosystem = Ecosystem {
        on: true,
        exclusions: vec![
            Exclusion::Circle {
                center: [0.0, 0.0],
                radius: 8.0,
            },
            Exclusion::Rect {
                center: [12.0, -10.0],
                size: [10.0, 8.0],
            },
        ],
        ..Ecosystem::default()
    };
    let field = EcosystemField::from_forest(&forest);
    assert!(field.excluded(0.0, 0.0));
    assert!(field.excluded(7.9, 0.0));
    assert!(!field.excluded(8.1, 0.0));
    assert!(field.excluded(12.0, -10.0));
    assert!(field.excluded(16.9, -6.1));
    assert!(!field.excluded(17.1, -10.0));
    assert!(!field.excluded(-12.0, 10.0));
    assert_eq!(field.density_at(0.0, 0.0), 0.0);
    assert_eq!(field.density_at(12.0, -10.0), 0.0);

    let trees = instances(&forest);
    assert!(trees.len() > 40, "some trees stay: {}", trees.len());
    for tree in &trees {
        let [x, z] = tree.position;
        for area in &forest.ecosystem.exclusions {
            assert!(
                !area.contains(x, z),
                "tree at ({x}, {z}) landed inside {}",
                area.label()
            );
        }
        assert!(
            !(x.abs() <= 8.0 && z.abs() <= 8.0 && x * x + z * z <= 64.0 + 1e-3),
            "tree at ({x}, {z}) is inside the circle"
        );
    }
    // The open forest does stand trees inside the circle, so the exclusion
    // is what keeps them out.
    let mut open = forest.clone();
    open.ecosystem.exclusions.clear();
    let inside = instances(&open)
        .iter()
        .filter(|tree| tree.position[0].hypot(tree.position[1]) <= 8.0)
        .count();
    assert!(
        inside > 3,
        "the open forest has trees in the circle: {inside}"
    );
}

#[test]
fn a_slope_limit_removes_trees_from_the_slope() {
    // The heightfield ground is the terrain the ecosystem reads.
    let mut open = hill_forest(40.0, 40.0, 180);
    open.slope_max = 90.0;
    open.slope_min = 0.0;
    let field = EcosystemField::from_forest(&open);
    let mut steep_open = 0usize;
    for tree in instances(&open) {
        let [x, z] = tree.position;
        assert!((field.slope(x, z) - open.slope_at(x, z)).abs() < 0.05);
        if field.slope(x, z) > 16.0 {
            steep_open += 1;
        }
    }
    assert!(
        steep_open > 20,
        "the test hills should have steep ground: {steep_open}"
    );

    let mut limited = open.clone();
    limited.ecosystem = Ecosystem {
        on: true,
        slope_limit: 10.0,
        ..Ecosystem::default()
    };
    let limit_field = EcosystemField::from_forest(&limited);
    let trees = instances(&limited);
    assert!(!trees.is_empty(), "gentle ground still holds trees");
    for tree in &trees {
        let slope = limit_field.slope(tree.position[0], tree.position[1]);
        assert!(
            slope <= 10.0 + 0.05,
            "tree at {:?} on a {slope} degree slope, limit 10",
            tree.position
        );
    }
    // The Ground cover density agrees: steep ground is empty, gentle is not.
    let mut gentle = 0usize;
    let mut steep = 0usize;
    for ix in -20..=20 {
        for iz in -20..=20 {
            let x = ix as f32 * 0.9;
            let z = iz as f32 * 0.9;
            let density = limit_field.density_at(x, z);
            if limit_field.slope(x, z) > 11.0 {
                assert_eq!(density, 0.0);
                steep += 1;
            } else if density > 0.9 {
                gentle += 1;
            }
        }
    }
    assert!(steep > 50 && gentle > 50, "steep {steep}, gentle {gentle}");
}

#[test]
fn an_elevation_band_and_species_bands_sort_the_species() {
    let mut forest = hill_forest(36.0, 36.0, 120);
    forest.seed = 9;
    // General band first: only the lower ground is open at all.
    forest.ecosystem = Ecosystem {
        on: true,
        elevation_min: -100.0,
        elevation_max: 1.0,
        ..Ecosystem::default()
    };
    let banded = instances(&forest);
    assert!(!banded.is_empty());
    for tree in &banded {
        let elevation = forest.height_at(tree.position[0], tree.position[1]);
        assert!(
            elevation <= 1.0 + 0.01,
            "tree at elevation {elevation} is above the band"
        );
    }

    // Species preferences: one low species and one high species, the whole
    // hill open. Each tree lands only where its own species fits, and both
    // species come out of the same seed.
    let mut mixed = hill_forest(36.0, 36.0, 120);
    mixed.seed = 9;
    mixed.ecosystem = Ecosystem {
        on: true,
        ..Ecosystem::default()
    };
    let mut low = species("Low oak");
    low.elevation_range = [-100.0, 0.0];
    let mut high = species("High oak");
    high.elevation_range = [0.0, 100.0];
    mixed.species = vec![low, high];
    let field = EcosystemField::from_forest(&mixed);
    let trees = instances(&mixed);
    assert!(
        trees.len() > 40,
        "mixed forest keeps trees: {}",
        trees.len()
    );
    let mut low_count = 0usize;
    let mut high_count = 0usize;
    for tree in &trees {
        let entry = &mixed.species[tree.species as usize];
        let [x, z] = tree.position;
        let elevation = field.elevation(x, z);
        assert!(
            elevation >= entry.elevation_range[0] - 0.01
                && elevation <= entry.elevation_range[1] + 0.01,
            "{} at ({x}, {z}) elevation {elevation} is outside {:?}",
            entry.name,
            entry.elevation_range
        );
        assert!(field.fits(
            entry.elevation_range,
            entry.slope_range,
            entry.moisture_range,
            x,
            z
        ));
        if tree.species == 0 {
            low_count += 1;
        } else {
            high_count += 1;
        }
    }
    assert!(
        low_count > 5 && high_count > 5,
        "both species should settle: low {low_count}, high {high_count}"
    );
    // The heightfield has ground on both sides of zero.
    let mut lows = 0usize;
    let mut highs = 0usize;
    for ix in -18..=18 {
        for iz in -18..=18 {
            if forest.height_at(ix as f32, iz as f32) <= 0.0 {
                lows += 1;
            } else {
                highs += 1;
            }
        }
    }
    assert!(lows > 20 && highs > 20);
}

#[test]
fn a_moisture_map_and_a_distribution_mask_shape_the_density() {
    let dir = tempfile::tempdir().expect("temp dir");
    let moisture_path = write_split_map(dir.path(), "moisture.png", 0.05, 0.95);
    let mask_path = write_split_map(dir.path(), "mask.png", 1.0, 0.0);

    // Moisture map: only the right half is wet enough.
    let mut wet = flat_forest(40.0, 30.0, 100);
    wet.ecosystem = Ecosystem {
        on: true,
        moisture_map: moisture_path.clone(),
        moisture_min: 0.6,
        moisture_max: 1.0,
        ..Ecosystem::default()
    };
    let field = EcosystemField::from_forest(&wet);
    assert!(field.moisture(-10.0, 0.0) < 0.1);
    assert!(field.moisture(10.0, 0.0) > 0.9);
    assert_eq!(field.density_at(-10.0, 0.0), 0.0);
    assert!(field.density_at(10.0, 0.0) > 0.99);
    let trees = instances(&wet);
    assert!(trees.len() > 25, "wet half keeps trees: {}", trees.len());
    for tree in &trees {
        assert!(
            tree.position[0] > -0.05,
            "tree at {:?} stands on dry ground",
            tree.position
        );
        let moisture = field.moisture(tree.position[0], tree.position[1]);
        assert!(moisture >= 0.6 - 0.02, "moisture {moisture}");
    }

    // A seeded moisture field is used when no map is set.
    let mut seeded = wet.clone();
    seeded.ecosystem.moisture_map.clear();
    seeded.ecosystem.moisture_min = 0.0;
    seeded.ecosystem.moisture_max = 1.0;
    let seeded_field = EcosystemField::from_forest(&seeded);
    let mut spread = 0.0f32;
    let mut min = 1.0f32;
    let mut max = 0.0f32;
    for ix in -10..=10 {
        let value = seeded_field.moisture(ix as f32 * 2.0, 3.0);
        min = min.min(value);
        max = max.max(value);
        spread += value;
    }
    assert!(max - min > 0.1, "seeded moisture varies: {min} to {max}");
    assert!(spread > 0.0);

    // Species moisture preferences sort by the map too.
    let mut mixed = wet.clone();
    mixed.ecosystem.moisture_min = 0.0;
    let mut dry_lover = species("Dry oak");
    dry_lover.moisture_range = [0.0, 0.4];
    let mut wet_lover = species("Wet oak");
    wet_lover.moisture_range = [0.6, 1.0];
    mixed.species = vec![dry_lover, wet_lover];
    let mixed_field = EcosystemField::from_forest(&mixed);
    let mut dry_count = 0usize;
    let mut wet_count = 0usize;
    for tree in instances(&mixed) {
        let entry = &mixed.species[tree.species as usize];
        let moisture = mixed_field.moisture(tree.position[0], tree.position[1]);
        assert!(
            moisture >= entry.moisture_range[0] - 0.02
                && moisture <= entry.moisture_range[1] + 0.02,
            "{} at moisture {moisture}",
            entry.name
        );
        if tree.species == 0 {
            assert!(tree.position[0] < 0.05);
            dry_count += 1;
        } else {
            assert!(tree.position[0] > -0.05);
            wet_count += 1;
        }
    }
    assert!(
        dry_count > 5 && wet_count > 5,
        "dry {dry_count}, wet {wet_count}"
    );

    // Distribution mask: white left half keeps trees, black right half is
    // empty and zero density.
    let mut masked = flat_forest(40.0, 30.0, 100);
    masked.ecosystem = Ecosystem {
        on: true,
        mask: mask_path,
        ..Ecosystem::default()
    };
    let mask_field = EcosystemField::from_forest(&masked);
    assert!(mask_field.mask_value(-10.0, 0.0) > 0.99);
    assert!(mask_field.mask_value(10.0, 0.0) < 0.01);
    assert!(mask_field.density_at(-10.0, 0.0) > 0.99);
    assert_eq!(mask_field.density_at(10.0, 0.0), 0.0);
    let trees = instances(&masked);
    assert!(trees.len() > 20, "masked half keeps trees: {}", trees.len());
    let mut in_white = 0usize;
    for tree in &trees {
        let [x, z] = tree.position;
        assert!(
            mask_field.mask_value(x, z) > 0.0,
            "tree at {:?} stands on black mask",
            tree.position
        );
        if x < 0.0 {
            in_white += 1;
        }
    }
    assert!(
        in_white > trees.len() / 2,
        "most trees stand in the white half: {in_white} of {}",
        trees.len()
    );

    // A fully black mask removes every tree: the distribution mask is a hard
    // stop where it is black.
    let black_path = write_split_map(dir.path(), "black.png", 0.0, 0.0);
    let mut blocked = flat_forest(30.0, 30.0, 40);
    blocked.ecosystem = Ecosystem {
        on: true,
        mask: black_path,
        ..Ecosystem::default()
    };
    let blocked_field = EcosystemField::from_forest(&blocked);
    assert_eq!(blocked_field.density_at(0.0, 0.0), 0.0);
    assert!(
        instances(&blocked).is_empty(),
        "a black mask leaves no trees"
    );
}

#[test]
fn competition_spacing_thins_crowded_trees() {
    // The rule itself: earlier trees stay, later ones inside the floor go.
    let placed = vec![
        [0.0f32, 0.0],
        [1.0, 0.0],
        [5.0, 0.0],
        [5.5, 0.2],
        [10.0, 0.0],
    ];
    let (kept, removed) = thin_competition(&placed, |point| *point, 2.0);
    assert_eq!(kept, vec![[0.0, 0.0], [5.0, 0.0], [10.0, 0.0]]);
    assert_eq!(removed, 2);
    let (all, none) = thin_competition(&placed, |point| *point, 0.0);
    assert_eq!(all.len(), 5);
    assert_eq!(none, 0);

    // In a forest the floor leaves no two trees closer than the spacing.
    let mut dense = flat_forest(30.0, 30.0, 300);
    let open = dense.clone();
    dense.ecosystem = Ecosystem {
        on: true,
        spacing: 5.0,
        ..Ecosystem::default()
    };
    let open_trees = instances(&open);
    let trees = instances(&dense);
    assert_eq!(open_trees.len(), 300);
    assert!(!trees.is_empty());
    assert!(
        trees.len() < 80,
        "a 5 m floor on a 30 m square keeps fewer than 80 trees, got {}",
        trees.len()
    );
    for (index, a) in trees.iter().enumerate() {
        assert_eq!(a.index as usize, index, "tree indices are renumbered");
        for b in trees.iter().skip(index + 1) {
            let dx = a.position[0] - b.position[0];
            let dz = a.position[1] - b.position[1];
            let distance = dx.hypot(dz);
            assert!(
                distance >= 5.0 - 1e-3,
                "trees {} and {} are {distance} m apart",
                index,
                b.index
            );
        }
    }
    let field = EcosystemField::from_forest(&dense);
    assert!(field.is_active());
}

#[test]
fn canopy_layers_follow_tree_height() {
    assert_eq!(CanopyLayer::for_height(0.4), CanopyLayer::Ground);
    assert_eq!(CanopyLayer::for_height(1.199), CanopyLayer::Ground);
    assert_eq!(CanopyLayer::for_height(1.2), CanopyLayer::Understory);
    assert_eq!(CanopyLayer::for_height(3.9), CanopyLayer::Understory);
    assert_eq!(CanopyLayer::for_height(4.0), CanopyLayer::Canopy);
    assert_eq!(CanopyLayer::for_height(11.9), CanopyLayer::Canopy);
    assert_eq!(CanopyLayer::for_height(12.0), CanopyLayer::Emergent);
    assert_eq!(CanopyLayer::for_height(40.0), CanopyLayer::Emergent);
    assert_eq!(layer_height_bounds(CanopyLayer::Understory), (1.2, 4.0));
    assert_eq!(CanopyLayer::for_height(3.0).label(), "Understory");
    assert_eq!(CanopyLayer::for_height(3.0).id(), "understory");
    // Every layer has its own display colour.
    let colours: Vec<[u8; 3]> = CanopyLayer::ALL
        .iter()
        .map(|layer| layer.colour())
        .collect();
    for (index, colour) in colours.iter().enumerate() {
        assert!(!colours[..index].contains(colour));
    }

    // Build a real forest of four heights: a 16 m emergent, a 7 m canopy oak,
    // a 2.4 m understory oak and a 0.8 m ground sapling, each at the middle of
    // its band so the small scale jitter of the stand cannot cross a boundary.
    let params = tree_params();
    let mut giant_params = params.clone();
    giant_params.trunk_height = 16.0;
    // The smallest species scale is 0.4, so the understory and ground trees
    // need their own smaller plants rather than a shrunken oak.
    let mut understory_params = params.clone();
    understory_params.trunk_height = 3.2;
    understory_params.branch_start = 0.5;
    understory_params.branch_count = 4;
    understory_params.levels = 1;
    let mut sapling_params = params.clone();
    sapling_params.trunk_height = 1.8;
    sapling_params.branch_start = 0.4;
    sapling_params.branch_count = 3;
    sapling_params.levels = 1;
    // Scale every species to its layer's height band from its real mesh
    // height, so the layers stay right whatever the look defaults are.
    let height_of = |params: &TreeParams| -> f32 {
        grove::generator::generate(params).bounds.size().y.max(0.1)
    };
    let base_height = height_of(&params);
    let giant_height = height_of(&giant_params);
    let understory_height = height_of(&understory_params);
    let sapling_height = height_of(&sapling_params);
    let mut giant = ForestSpecies::from_definition(
        grove::species::SpeciesFile::from_plant("Giant oak", &giant_params, &Default::default()),
        1.0,
    );
    giant.scale_min = 16.0 / giant_height;
    giant.scale_max = giant.scale_min;
    let mut canopy = species("Canopy oak");
    canopy.scale_min = 7.0 / base_height;
    canopy.scale_max = canopy.scale_min;
    let mut understory = ForestSpecies::from_definition(
        grove::species::SpeciesFile::from_plant(
            "Understory oak",
            &understory_params,
            &Default::default(),
        ),
        1.0,
    );
    understory.scale_min = (2.4 / understory_height).clamp(0.4, 2.5);
    understory.scale_max = understory.scale_min;
    let mut sapling = ForestSpecies::from_definition(
        grove::species::SpeciesFile::from_plant(
            "Sapling oak",
            &sapling_params,
            &Default::default(),
        ),
        1.0,
    );
    sapling.scale_min = 0.8 / sapling_height;
    sapling.scale_max = sapling.scale_min;
    let mut forest = flat_forest(16.0, 8.0, 12);
    forest.seed = 3;
    forest.species = vec![giant, canopy, understory, sapling];
    let camera = ForestCamera::new(Vec3::new(0.0, 3.0, 12.0), 45.0, &params, 3);
    let scene = ForestScene::build(&params, &forest, 1.0, &camera, None);
    assert_eq!(scene.len(), 12);
    let layers = scene.layers();
    assert_eq!(layers.len(), scene.len());
    let counts = scene.layer_counts();
    assert_eq!(counts.iter().sum::<usize>(), scene.len());
    let mut seen = [0usize; 4];
    for (index, layer) in layers.iter().enumerate() {
        let height = scene.tree_height_at(index);
        assert_eq!(
            *layer,
            CanopyLayer::for_height(height),
            "tree {index} is {height} m tall"
        );
        let slot = match layer {
            CanopyLayer::Emergent => 0,
            CanopyLayer::Canopy => 1,
            CanopyLayer::Understory => 2,
            CanopyLayer::Ground => 3,
        };
        seen[slot] += 1;
    }
    assert_eq!(seen, counts);
    assert_eq!(seen, [3, 3, 3, 3], "one layer per species: {counts:?}");
    for (index, tree) in scene.trees.iter().enumerate() {
        let expected = match tree.instance.species {
            0 => CanopyLayer::Emergent,
            1 => CanopyLayer::Canopy,
            2 => CanopyLayer::Understory,
            _ => CanopyLayer::Ground,
        };
        assert_eq!(layers[index], expected);
    }
}

struct McpClient {
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
}

impl McpClient {
    fn start() -> Self {
        let mut child = Command::new(env!("CARGO_BIN_EXE_grove"))
            .arg("--mcp")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .expect("start grove --mcp");
        let stdin = child.stdin.take().expect("stdin");
        let stdout = BufReader::new(child.stdout.take().expect("stdout"));
        Self {
            child,
            stdin,
            stdout,
        }
    }

    fn request(&mut self, id: u64, method: &str, params: Value) -> Value {
        let line = serde_json::to_string(&json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": method,
            "params": params,
        }))
        .expect("json");
        writeln!(self.stdin, "{line}").expect("write request");
        self.stdin.flush().expect("flush");
        let mut reply = String::new();
        self.stdout.read_line(&mut reply).expect("read response");
        serde_json::from_str(&reply).expect("response json")
    }

    fn call_tool(&mut self, id: u64, name: &str, arguments: Value) -> String {
        let response = self.request(
            id,
            "tools/call",
            json!({ "name": name, "arguments": arguments }),
        );
        let result = &response["result"];
        assert_eq!(result["isError"], false, "tool {name} failed: {result}");
        result["content"][0]["text"]
            .as_str()
            .expect("text")
            .to_owned()
    }
}

impl Drop for McpClient {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[test]
fn ecosystems_save_in_forest_files_forest_json_cli_and_mcp() {
    // Forest file round trip with every new field.
    let mut forest = flat_forest(30.0, 30.0, 20);
    forest.ecosystem = Ecosystem {
        on: true,
        elevation_min: -2.0,
        elevation_max: 6.0,
        slope_limit: 24.0,
        moisture_min: 0.2,
        moisture_max: 0.8,
        moisture_map: "moist.png".to_owned(),
        mask: "mask.png".to_owned(),
        exclusions: vec![
            Exclusion::Circle {
                center: [1.0, 2.0],
                radius: 3.0,
            },
            Exclusion::Rect {
                center: [4.0, 5.0],
                size: [6.0, 7.0],
            },
        ],
        spacing: 1.5,
        ..Ecosystem::default()
    };
    let mut low = species("Low oak");
    low.elevation_range = [-5.0, 2.0];
    low.slope_range = [0.0, 20.0];
    low.moisture_range = [0.1, 0.5];
    forest.species = vec![low];
    let text = serde_json::to_string(&forest).expect("forest json");
    let round: ForestParams = serde_json::from_str(&text).expect("load forest");
    assert_eq!(round.ecosystem, forest.ecosystem.clamped());
    assert_eq!(round.species[0].elevation_range, [-5.0, 2.0]);
    assert_eq!(round.species[0].slope_range, [0.0, 20.0]);
    assert_eq!(round.species[0].moisture_range, [0.1, 0.5]);

    // forest.json carries the ecosystem block, exclusions and species prefs.
    let json_text =
        grove::export::forest::forest_json_text_with(&forest, &[]).expect("forest.json");
    let value: Value = serde_json::from_str(&json_text).expect("parse forest.json");
    let eco = &value["forest"]["ecosystem"];
    assert_eq!(eco["on"], true);
    let number = |value: &Value| value.as_f64().expect("number");
    assert!((number(&eco["elevation_min"]) + 2.0).abs() < 1e-4);
    assert!((number(&eco["elevation_max"]) - 6.0).abs() < 1e-4);
    assert!((number(&eco["slope_limit"]) - 24.0).abs() < 1e-4);
    assert!((number(&eco["moisture_min"]) - 0.2).abs() < 1e-5);
    assert!((number(&eco["moisture_max"]) - 0.8).abs() < 1e-5);
    assert_eq!(eco["moisture_map"], "moist.png");
    assert_eq!(eco["mask"], "mask.png");
    assert!((number(&eco["spacing"]) - 1.5).abs() < 1e-5);
    assert_eq!(eco["exclusions"][0]["shape"], "circle");
    assert!((number(&eco["exclusions"][0]["radius"]) - 3.0).abs() < 1e-5);
    assert_eq!(eco["exclusions"][1]["shape"], "rect");
    assert!((number(&eco["exclusions"][1]["size"][0]) - 6.0).abs() < 1e-5);
    assert!((number(&eco["exclusions"][1]["size"][1]) - 7.0).abs() < 1e-5);
    let prefs = &value["forest"]["species"][0];
    let range = |value: &Value| -> [f32; 2] {
        [
            value[0].as_f64().unwrap() as f32,
            value[1].as_f64().unwrap() as f32,
        ]
    };
    assert_eq!(range(&prefs["elevation_range"]), [-5.0, 2.0]);
    assert_eq!(range(&prefs["slope_range"]), [0.0, 20.0]);
    assert_eq!(range(&prefs["moisture_range"]), [0.1, 0.5]);

    // CLI: every ecosystem flag reaches the scene's forest and switches it
    // into Forest mode.
    let dir = tempfile::tempdir().expect("temp dir");
    let scene_path = dir.path().join("eco_scene.json");
    let output = Command::new(env!("CARGO_BIN_EXE_grove"))
        .args([
            "new",
            "--preset",
            "oak",
            "--seed",
            "4",
            "--eco",
            "on",
            "--eco-elevation-min",
            "-2",
            "--eco-elevation-max",
            "6",
            "--eco-slope-limit",
            "22",
            "--eco-moisture-min",
            "0.2",
            "--eco-moisture-max",
            "0.8",
            "--eco-moisture-map",
            "moist.png",
            "--eco-mask",
            "mask.png",
            "--eco-exclude-circle",
            "1,2,3",
            "--eco-exclude-rect",
            "4,5,6,7",
            "--eco-spacing",
            "1.5",
            "--out",
            scene_path.to_str().expect("path"),
        ])
        .output()
        .expect("run grove new");
    assert!(
        output.status.success(),
        "grove new failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let scene = grove::scene::load_scene(&scene_path).expect("load scene");
    let eco = &scene.forest.ecosystem;
    assert!(eco.on);
    assert_eq!(eco.elevation_min, -2.0);
    assert_eq!(eco.elevation_max, 6.0);
    assert_eq!(eco.slope_limit, 22.0);
    assert_eq!(eco.moisture_min, 0.2);
    assert_eq!(eco.moisture_max, 0.8);
    assert_eq!(eco.moisture_map, "moist.png");
    assert_eq!(eco.mask, "mask.png");
    assert_eq!(eco.spacing, 1.5);
    assert_eq!(eco.exclusions.len(), 2);
    assert_eq!(
        eco.exclusions[0],
        Exclusion::Circle {
            center: [1.0, 2.0],
            radius: 3.0
        }
    );
    assert_eq!(
        eco.exclusions[1],
        Exclusion::Rect {
            center: [4.0, 5.0],
            size: [6.0, 7.0]
        }
    );

    // MCP: schemas document the fields and new_tree applies them.
    let mut client = McpClient::start();
    let init = client.request(
        1,
        "initialize",
        json!({
            "protocolVersion": "2025-06-18",
            "capabilities": {},
            "clientInfo": { "name": "grove-eco-test", "version": "1" },
        }),
    );
    assert_eq!(init["result"]["serverInfo"]["name"], "grove");
    let line =
        serde_json::to_string(&json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }))
            .unwrap();
    writeln!(client.stdin, "{line}").unwrap();
    client.stdin.flush().unwrap();
    let tools = client.request(2, "tools/list", json!({}));
    let list = tools["result"]["tools"].as_array().expect("tools");
    for tool_name in ["new_tree", "export", "render_preview", "preset_save"] {
        let tool = list
            .iter()
            .find(|tool| tool["name"] == tool_name)
            .unwrap_or_else(|| panic!("missing tool {tool_name}"));
        let props = &tool["inputSchema"]["properties"];
        for field in [
            "eco",
            "eco_elevation_min",
            "eco_elevation_max",
            "eco_slope_limit",
            "eco_moisture_min",
            "eco_moisture_max",
            "eco_moisture_map",
            "eco_mask",
            "eco_exclusions",
            "eco_spacing",
        ] {
            assert!(
                props.get(field).is_some(),
                "{tool_name} schema needs {field}"
            );
        }
    }
    let mcp_scene = dir.path().join("mcp_eco.json");
    let created = client.call_tool(
        3,
        "new_tree",
        json!({
            "preset": "oak",
            "seed": 11,
            "eco": true,
            "eco_elevation_min": -3,
            "eco_elevation_max": 4,
            "eco_slope_limit": 18,
            "eco_moisture_min": 0.3,
            "eco_moisture_max": 0.7,
            "eco_moisture_map": "m.png",
            "eco_mask": "k.png",
            "eco_exclusions": [
                { "shape": "circle", "center": [2, 3], "radius": 4 },
                { "shape": "rect", "center": [-1, -2], "size": [5, 6] }
            ],
            "eco_spacing": 2.5,
            "out": mcp_scene.to_str().expect("path"),
        }),
    );
    assert!(created.contains("Created"), "{created}");
    let saved = grove::scene::load_scene(&mcp_scene).expect("load the MCP scene");
    let eco = &saved.forest.ecosystem;
    assert!(eco.on);
    assert_eq!(eco.elevation_min, -3.0);
    assert_eq!(eco.elevation_max, 4.0);
    assert_eq!(eco.slope_limit, 18.0);
    assert_eq!(eco.moisture_min, 0.3);
    assert_eq!(eco.moisture_max, 0.7);
    assert_eq!(eco.moisture_map, "m.png");
    assert_eq!(eco.mask, "k.png");
    assert_eq!(eco.spacing, 2.5);
    assert_eq!(eco.exclusions.len(), 2);
    assert_eq!(
        eco.exclusions[0],
        Exclusion::Circle {
            center: [2.0, 3.0],
            radius: 4.0
        }
    );
    assert_eq!(
        eco.exclusions[1],
        Exclusion::Rect {
            center: [-1.0, -2.0],
            size: [5.0, 6.0]
        }
    );
}
