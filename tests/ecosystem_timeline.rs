//! Ecosystem timeline: a whole mixed stand runs through years with growth,
//! spread, seed fall and die-off, and any year scrubs back deterministically
//! from the forest seed.

use grove::model::{Materials, TreeParams, Wind};
use grove::scene::SceneFile;
use grove::tree::ecosystem_preset::{self, EcosystemPreset};
use grove::tree::forest::{self, ForestParams, SceneMode, TreeInstance};
use grove::tree::timeline::{
    self, EcosystemTimeline, MAX_TIMELINE_TREES, TIMELINE_INDEX_BASE, TIMELINE_SEED_BASE,
};

fn mixed_preset(seed: u64) -> EcosystemPreset {
    let mut preset = ecosystem_preset::builtin("Oak woodland").expect("Oak woodland");
    preset.name = "Timeline woodland".to_owned();
    preset.width = 28.0;
    preset.depth = 28.0;
    preset.density = 1.4;
    preset.spacing = 0.8;
    preset.hill_height = 2.5;
    preset.hill_scale = 22.0;
    preset.seed = seed;
    preset.mix.retain(|entry| {
        matches!(
            entry.species.as_str(),
            "oak" | "hawthorn" | "hazel" | "meadow_grass"
        )
    });
    preset
}

fn mixed_forest(seed: u64) -> ForestParams {
    let mut forest = mixed_preset(seed).build(Some(seed)).expect("build preset");
    forest.timeline = EcosystemTimeline {
        on: true,
        years: 50.0,
        year: 0.0,
        seed_fall: 0.5,
        spread: 12.0,
        die_off: 0.35,
    };
    forest
}

fn plain_forest(seed: u64) -> ForestParams {
    mixed_preset(seed).build(Some(seed)).expect("build preset")
}

fn find<'a>(trees: &'a [TreeInstance], tree: &TreeInstance) -> Option<&'a TreeInstance> {
    trees
        .iter()
        .find(|other| other.index == tree.index && other.seed_offset == tree.seed_offset)
}

#[test]
fn fifty_year_scrub_of_a_mixed_preset_is_deterministic_from_the_seed() {
    let forest = mixed_forest(41);
    assert!(forest.species.len() >= 2, "the preset is a mixed stand");
    let base = forest::base_instances(&forest);
    assert!(base.len() >= 4, "the mixed stand has trees: {}", base.len());
    assert!(base.iter().any(|tree| tree.species != base[0].species));

    let first = timeline::simulate(&forest, &base);
    let second = timeline::simulate(&forest, &base);
    assert_eq!(first, second, "same forest and seed give the same run");
    assert_eq!(first.years.len(), 51, "year 0 to year 50");
    assert_eq!(first.base_trees, base.len());
    assert!(first.peak_living >= base.len());
    for (year, frame) in first.years.iter().enumerate() {
        assert_eq!(frame.year as usize, year);
        assert_eq!(frame.trees.len(), frame.living);
        for tree in &frame.trees {
            let age = tree.age.expect("every timeline tree carries an age");
            assert!(age >= 0.0 && age.is_finite());
        }
    }
    // Scrubbing straight to year 50 gives exactly the last frame.
    let year_50 = timeline::at_year(&forest, &base, 50);
    assert_eq!(year_50, first.years[50]);

    // Another seed changes the run.
    let other = mixed_forest(99);
    let other_base = forest::base_instances(&other);
    let other_run = timeline::simulate(&other, &other_base);
    assert_ne!(other_run, first, "another seed gives another timeline");
    assert_ne!(other_base, base);
}

#[test]
fn trees_grow_older_every_year_and_stage_advances() {
    let mut forest = mixed_forest(7);
    forest.timeline.seed_fall = 0.0;
    forest.timeline.die_off = 0.0;
    let base = forest::base_instances(&forest);
    let first = base[0];
    let run = timeline::simulate(&forest, &base);
    let start = run.years[0].trees[0].age.expect("year 0 age");
    let mut previous = start;
    for frame in &run.years[1..] {
        let tree = find(&frame.trees, &first).expect("the tree stands all 50 years");
        let age = tree.age.expect("age set");
        assert!(
            age > previous,
            "year {} did not grow: {previous} then {age}",
            frame.year
        );
        assert!(age - previous <= 1.0 + 1e-3, "a year ages at most one year");
        previous = age;
    }
    assert!(
        previous > start + 10.0,
        "50 years of growth: {start} to {previous}"
    );
    // The age curve turns the older tree into a later stage.
    let lifespan = forest.lifespan;
    let growth_rate = forest.growth_rate;
    let (start_stage, _) = grove::tree::growth::age_to_stage(start, lifespan, growth_rate);
    let (end_stage, _) = grove::tree::growth::age_to_stage(previous, lifespan, growth_rate);
    assert!(
        end_stage.index() >= start_stage.index(),
        "a tree does not go backwards: {:?} to {:?}",
        start_stage,
        end_stage
    );
    assert!(
        run.years.iter().any(|frame| frame.born == 0),
        "seed fall 0 grows no children"
    );
    assert!(
        run.years[50]
            .trees
            .iter()
            .all(|tree| tree.index < TIMELINE_INDEX_BASE),
        "no children exist when seed fall is off"
    );
}

#[test]
fn seed_fall_spreads_children_around_their_parents() {
    let mut forest = mixed_forest(23);
    forest.timeline.seed_fall = 1.0;
    forest.timeline.die_off = 0.0;
    let base = forest::base_instances(&forest);
    let run = timeline::simulate(&forest, &base);
    let born: usize = run.years.iter().map(|frame| frame.born).sum();
    assert!(born > 0, "seed fall grew no children");
    let mut children = 0usize;
    // Track every tree and position seen in earlier years, so each new child
    // is checked against a real parent that stood the year before.
    let mut earlier: Vec<[f32; 2]> = base.iter().map(|tree| tree.position).collect();
    let mut seen: std::collections::BTreeSet<(u32, u64)> = base
        .iter()
        .map(|tree| (tree.index, tree.seed_offset))
        .collect();
    for frame in &run.years[1..] {
        for tree in &frame.trees {
            if !seen.insert((tree.index, tree.seed_offset)) {
                continue;
            }
            assert!(
                tree.index >= TIMELINE_INDEX_BASE,
                "year {} has an unexpected new tree {}",
                frame.year,
                tree.index
            );
            assert!(
                frame.born > 0,
                "year {} has a new tree but born is 0",
                frame.year
            );
            let nearest = earlier
                .iter()
                .map(|parent| {
                    let dx = parent[0] - tree.position[0];
                    let dz = parent[1] - tree.position[1];
                    (dx * dx + dz * dz).sqrt()
                })
                .fold(f32::INFINITY, f32::min);
            assert!(
                nearest <= forest.timeline.spread + 1e-3,
                "year {} child at {:?} is {nearest} m from any parent (spread {})",
                frame.year,
                tree.position,
                forest.timeline.spread
            );
            assert!(
                tree.seed_offset >= TIMELINE_SEED_BASE,
                "a child uses a fresh seed step"
            );
            assert!(
                tree.age.is_some_and(|age| (age - 0.0).abs() < 1e-6),
                "a newborn child starts at age 0: {:?}",
                tree.age
            );
            assert!(tree.index < TIMELINE_INDEX_BASE + 1_000_000);
            children += 1;
        }
        for tree in &frame.trees {
            earlier.push(tree.position);
        }
        assert!(frame.living <= MAX_TIMELINE_TREES, "stand stays bounded");
    }
    assert_eq!(
        children,
        run.years.iter().map(|frame| frame.born).sum::<usize>(),
        "born counts every new child once"
    );
    let unique = run.years[50]
        .trees
        .iter()
        .filter(|tree| tree.index >= TIMELINE_INDEX_BASE)
        .count();
    assert!(
        unique > 0,
        "children survive to the end of at least one run: {children} born in the frames"
    );
    // Children at every frame respect the spread distance.
    let mutate = |forest: &mut ForestParams| {
        forest.timeline.spread = 4.0;
        forest.timeline.seed_fall = 1.0;
        forest.timeline.die_off = 0.0;
    };
    let mut narrow = forest.clone();
    mutate(&mut narrow);
    let narrow_base = forest::base_instances(&narrow);
    let narrow_run = timeline::simulate(&narrow, &narrow_base);
    let narrow_born: Vec<[f32; 2]> = narrow_run
        .years
        .iter()
        .flat_map(|frame| frame.trees.iter())
        .filter(|tree| tree.index >= TIMELINE_INDEX_BASE)
        .map(|tree| tree.position)
        .collect();
    assert!(!narrow_born.is_empty(), "narrow spread still seeds");
    let mut all_parent_positions: Vec<[f32; 2]> = narrow_base
        .iter()
        .map(|tree| tree.position)
        .chain(narrow_born.iter().copied())
        .collect();
    all_parent_positions.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
    let width = narrow.width * 0.5;
    let depth = narrow.depth * 0.5;
    for position in &narrow_born {
        assert!(position[0].abs() <= width + 1e-3 && position[1].abs() <= depth + 1e-3);
    }
}

#[test]
fn die_off_removes_old_and_crowded_trees() {
    let mut forest = mixed_forest(5);
    forest.timeline.seed_fall = 0.0;
    forest.timeline.die_off = 1.0;
    let base = forest::base_instances(&forest);
    let run = timeline::simulate(&forest, &base);
    let died: usize = run.years.iter().map(|frame| frame.died).sum();
    assert!(died > 0, "die_off 1.0 killed no tree");
    assert!(
        run.years[50].living < base.len(),
        "the stand thinned: {} then {}",
        base.len(),
        run.years[50].living
    );
    assert_eq!(run.years[50].living, base.len() - died);

    // With die-off off and seed fall off, every tree stands for 50 years.
    let mut calm = mixed_forest(5);
    calm.timeline.seed_fall = 0.0;
    calm.timeline.die_off = 0.0;
    let calm_base = forest::base_instances(&calm);
    let calm_run = timeline::simulate(&calm, &calm_base);
    assert!(calm_run.years.iter().all(|frame| frame.died == 0));
    assert_eq!(calm_run.years[50].living, calm_base.len());
    for tree in &calm_run.years[50].trees {
        assert!(find(&calm_base, tree).is_some(), "a calm tree disappeared");
    }
    assert!(calm_run.years[50].living <= MAX_TIMELINE_TREES);
}

#[test]
fn scrubbing_years_matches_the_full_run_and_age_cache_agrees() {
    let mut forest = mixed_forest(31);
    forest.timeline.year = 0.0;
    let base = forest::base_instances(&forest);
    let run = timeline::simulate(&forest, &base);
    for year in 0..=50u32 {
        assert_eq!(
            timeline::at_year(&forest, &base, year),
            run.years[year as usize],
            "scrub to year {year}"
        );
    }
    // Back and forth gives the same frames again.
    for year in (0..=50u32).rev() {
        assert_eq!(
            timeline::at_year(&forest, &base, year),
            run.years[year as usize]
        );
    }
    assert_eq!(
        timeline::at_year(&forest, &base, 9_999),
        run.years[50],
        "a year past the end clamps to the end"
    );

    // age_at_year reads the cached stand at the scrub year.
    let mut scrubbed = forest.clone();
    scrubbed.timeline.year = 25.0;
    assert_eq!(scrubbed.timeline.whole_year(), 25);
    let frame = timeline::at_year(&scrubbed, &base, 25);
    let tree = &frame.trees[0];
    let age = timeline::age_at_year(&scrubbed, tree.index).expect("tree age at year 25");
    assert_eq!(
        age,
        tree.age.expect("frame age"),
        "cached age matches the frame"
    );
    let missing = timeline::age_at_year(&scrubbed, 9_999_999);
    assert!(missing.is_none(), "an absent tree has no timeline age");

    // Year scrub clamps below 0 and above the run.
    let mut low = scrubbed.clone();
    low.timeline.year = -8.0;
    assert_eq!(low.timeline.clamped().whole_year(), 0);
    let mut high = scrubbed.clone();
    high.timeline.year = 500.0;
    assert_eq!(high.timeline.clamped().whole_year(), 50);

    // Timeline off has no timeline age.
    let mut off = forest.clone();
    off.timeline.on = false;
    assert!(timeline::age_at_year(&off, tree.index).is_none());
}

#[test]
fn timeline_settings_clamp_and_round_trip_in_scenes() {
    let wild = EcosystemTimeline {
        on: true,
        years: 0.0,
        year: -5.0,
        seed_fall: 9.0,
        spread: 99.0,
        die_off: -1.0,
    }
    .clamped();
    assert!(EcosystemTimeline::YEARS_RANGE.contains(&wild.years));
    assert_eq!(wild.years, 1.0);
    assert_eq!(wild.year, 0.0);
    assert_eq!(wild.seed_fall, 1.0);
    assert_eq!(wild.spread, 40.0);
    assert_eq!(wild.die_off, 0.0);
    assert!(!EcosystemTimeline::default().on);
    assert!(EcosystemTimeline::default().is_default());
    assert!(!wild.is_default());

    // Default forest JSON has no timeline noise.
    let default_text = serde_json::to_string(&ForestParams::default()).expect("default json");
    assert!(
        !default_text.contains("\"timeline\""),
        "default forest must not carry a timeline field"
    );

    // Scene with the timeline on and scrubbed to year 25 round-trips.
    let mut forest = mixed_forest(13);
    forest.timeline.year = 25.0;
    let base = forest::base_instances(&forest);
    let expected = timeline::at_year(&forest, &base, 25);
    let mut scene = SceneFile::new(
        TreeParams::default(),
        Materials::default(),
        Wind::default(),
        2,
        1.0,
    );
    scene.mode = SceneMode::Forest;
    scene.forest = forest.clone();
    let text = scene.to_json().expect("scene json");
    let back = SceneFile::from_json(&text).expect("scene back");
    assert_eq!(back.forest.timeline, forest.timeline);
    assert_eq!(back.forest.timeline.on, true);
    assert_eq!(back.forest.timeline.whole_year(), 25);
    let back_base = forest::base_instances(&back.forest);
    assert_eq!(timeline::at_year(&back.forest, &back_base, 25), expected);

    // Plain forest file JSON round-trips the timeline fields too.
    let plain: ForestParams =
        serde_json::from_str(&serde_json::to_string(&forest).expect("forest json"))
            .expect("forest back");
    assert_eq!(plain.timeline, forest.timeline);

    // Timeline fields with the timeline off never touch the forest instances.
    let mut off = plain_forest(13);
    let plain_instances = forest::instances(&off);
    off.timeline = EcosystemTimeline {
        on: false,
        years: 80.0,
        year: 40.0,
        seed_fall: 1.0,
        spread: 30.0,
        die_off: 1.0,
    };
    assert_eq!(forest::instances(&off), plain_instances);
}
