//! Pass 9 item 4: reusable species traits, compatibility checks with an
//! advanced override, generation and ecosystem placement effects, species file
//! round trips and boundary cases.

use std::collections::BTreeSet;

use grove::tree::authoring::AuthoringProject;
use grove::tree::ecosystem::{NEUTRAL_LIGHT, NEUTRAL_MOISTURE};
use grove::tree::forest as forest_scatter;
use grove::tree::forest::{ForestParams, ForestSpecies};
use grove::tree::generator;
use grove::tree::library;
use grove::tree::organs::{OrganKind, OrganModule, builtin_organ_defs};
use grove::tree::plant_graph::GraphEngine;
use grove::tree::species_def::EnvironmentalTolerances;
use grove::tree::traits::{
    self, BranchingHabit, GrowthForm, LeafStrategy, ReproductiveStructures, RootStrategy,
    SeasonalBehaviour, SpeciesTraits,
};

fn mesh_fingerprint(mesh: &grove::mesh::TreeMesh) -> u64 {
    let mut value = 0xcbf2_9ce4_8422_2325u64;
    for (positions, indices) in [
        (&mesh.bark.positions, &mesh.bark.indices),
        (&mesh.leaves.positions, &mesh.leaves.indices),
    ] {
        for position in positions {
            for channel in position {
                value = (value ^ u64::from(channel.to_bits())).wrapping_mul(0x100_0000_01b3);
            }
        }
        for index in indices {
            value = (value ^ u64::from(*index)).wrapping_mul(0x100_0000_01b3);
        }
    }
    value
}

fn lavender() -> grove::tree::species::SpeciesFile {
    library::find("lavender")
        .expect("lavender is in the library")
        .species()
}

#[test]
fn every_preset_is_reusable_and_compatible_with_its_engines() {
    let engine_ids: BTreeSet<&str> = grove::tree::morphology::engines()
        .iter()
        .map(|engine| engine.id())
        .collect();
    let presets = traits::presets();
    assert!(presets.len() >= 8, "at least eight reusable presets");
    let mut ids = BTreeSet::new();
    let mut covered_engines = BTreeSet::new();
    for preset in &presets {
        assert!(ids.insert(preset.id.clone()), "duplicate preset id");
        assert!(!preset.engines.is_empty());
        preset
            .traits
            .validate()
            .expect("preset tolerances are valid");
        assert!(
            preset
                .traits
                .summary()
                .contains(preset.traits.growth_form.label())
        );
        for engine in &preset.engines {
            assert!(
                engine_ids.contains(engine.as_str()),
                "unknown engine {engine}"
            );
            covered_engines.insert(engine.clone());
            assert!(
                traits::validate_compatibility(engine, &preset.traits, &[], false).is_ok(),
                "preset {} claims {} but is rejected there",
                preset.id,
                engine
            );
            assert!(
                traits::presets_for_engine(engine)
                    .iter()
                    .any(|p| p.id == preset.id)
            );
        }
        // Every preset is rejected on at least one engine that it does not list.
        let rejected = engine_ids
            .iter()
            .filter(|engine| !preset.engines.iter().any(|listed| listed == *engine))
            .any(|engine| {
                traits::validate_compatibility(engine, &preset.traits, &[], false).is_err()
            });
        assert!(rejected, "preset {} is accepted everywhere", preset.id);
        assert_eq!(traits::preset(&preset.id).as_ref(), Some(preset));
        assert_eq!(
            SpeciesTraits::from_preset(&preset.id).as_ref(),
            Some(&preset.traits)
        );
    }
    // Every engine has at least one reusable preset and every preset for an
    // engine validates there.
    for engine in grove::tree::morphology::engines() {
        let choices = traits::presets_for_engine(engine.id());
        assert!(!choices.is_empty(), "engine {} has no preset", engine.id());
        for preset in &choices {
            traits::validate_compatibility(engine.id(), &preset.traits, &[], false)
                .unwrap_or_else(|error| panic!("{}: {error}", engine.id()));
        }
    }
    for engine in &engine_ids {
        assert!(
            covered_engines.contains(*engine),
            "engine {engine} has no preset"
        );
    }
    assert!(traits::preset("nope").is_none());
    assert!(SpeciesTraits::from_preset("nope").is_none());
    assert_eq!(traits::presets_for_engine("nope").len(), 0);
}

#[test]
fn trait_groups_affect_generation_and_survive_species_file_round_trips() {
    let base = lavender();
    assert_eq!(base.morphology.engine, "tuft");
    let base_traits = base.effective_traits();
    assert!(base.traits.is_some());
    let baseline_mesh = generator::generate_level(&base.params(), 0, 1.0);

    // Two compatible presets for the tuft engine build visibly different
    // plants on the same species.
    let mut meadow = base.clone();
    meadow
        .set_traits(traits::preset("meadow_tuft").unwrap().traits)
        .expect("meadow tuft fits the tuft engine");
    let mut herb = base.clone();
    herb.set_traits(traits::preset("rosette_herb").unwrap().traits)
        .expect("rosette herb fits the tuft engine");
    let meadow_mesh = generator::generate_level(&meadow.params(), 0, 1.0);
    let herb_mesh = generator::generate_level(&herb.params(), 0, 1.0);
    assert_ne!(mesh_fingerprint(&meadow_mesh), mesh_fingerprint(&herb_mesh));
    assert_ne!(
        mesh_fingerprint(&herb_mesh),
        mesh_fingerprint(&baseline_mesh)
    );
    let meadow_params = meadow.params();
    let herb_params = herb.params();
    assert!(!meadow_params.evergreen && !herb_params.evergreen);
    assert_ne!(meadow_params.leaf_density, herb_params.leaf_density);
    assert_ne!(meadow_params.roots.spread, herb_params.roots.spread);
    assert_ne!(meadow_params.flower_tint, herb_params.flower_tint);

    // Reproduction, root and seasonal groups each change the generator.
    let mut rooty = base.clone();
    let mut root_traits = base_traits.clone();
    root_traits.root_strategy = RootStrategy::Stolon;
    rooty.set_traits(root_traits).unwrap();
    assert!(rooty.params().roots.spread > base.params().roots.spread);
    let mut fruity = base.clone();
    let mut fruit_traits = base_traits.clone();
    fruit_traits.reproduction = ReproductiveStructures::SeedHeads;
    fruity.set_traits(fruit_traits).unwrap();
    assert_ne!(fruity.params().flower_tint, base.params().flower_tint);
    assert_ne!(fruity.params().leaf_density, base.params().leaf_density);
    let mut dormant = base.clone();
    let mut dormant_traits = base_traits.clone();
    dormant_traits.seasonal = SeasonalBehaviour::WinterDormant;
    dormant.set_traits(dormant_traits).unwrap();
    assert!(!dormant.params().evergreen);

    // Species file round trip keeps the trait block exactly.
    let chosen = traits::preset("meadow_tuft").unwrap();
    let mut saved = base.clone();
    saved.set_traits(chosen.traits.clone()).unwrap();
    let text = saved.to_json().expect("species JSON");
    assert!(text.contains("\"traits\""));
    assert!(text.contains("\"leaf_strategy\": \"grass_blade\""));
    assert!(text.contains("\"growth_form\": \"grass\""));
    let restored = grove::tree::species::SpeciesFile::from_json(&text).expect("reload species");
    assert_eq!(restored.traits, Some(chosen.traits.clone()));
    assert!(!restored.advanced_override);
    let saved_params = saved.params();
    let restored_params = restored.params();
    assert_eq!(restored_params.leaf_aspect, saved_params.leaf_aspect);
    assert_eq!(restored_params.leaf_density, saved_params.leaf_density);
    assert_eq!(restored_params.roots.spread, saved_params.roots.spread);
    assert_eq!(restored_params.flower_tint, saved_params.flower_tint);
    assert_eq!(restored_params.evergreen, saved_params.evergreen);
    assert_eq!(
        mesh_fingerprint(&generator::generate_level(&restored.params(), 0, 1.0)),
        mesh_fingerprint(&generator::generate_level(&saved.params(), 0, 1.0))
    );
    restored.validate().expect("round-tripped species is valid");
    // The descriptor view carries the same traits.
    let descriptor_json = serde_json::to_string(&restored.descriptor()).unwrap();
    let back = grove::tree::species::SpeciesFile::from_descriptor(
        serde_json::from_str(&descriptor_json).unwrap(),
    )
    .expect("descriptor round trip");
    assert_eq!(back.traits, Some(chosen.traits.clone()));

    // A species file JSON without a traits block still loads, validates and
    // keeps its stored generator settings untouched.
    let mut value: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert!(value.as_object_mut().unwrap().remove("traits").is_some());
    let legacy_text = serde_json::to_string(&value).unwrap();
    let legacy = grove::tree::species::SpeciesFile::from_json(&legacy_text).expect("legacy load");
    assert!(legacy.traits.is_none());
    legacy.validate().expect("legacy file is valid");
    assert_eq!(
        legacy.effective_traits(),
        SpeciesTraits::for_plant(
            legacy.form,
            legacy.generator.evergreen,
            &legacy.generator.species_builder
        )
    );
    assert_eq!(legacy.params(), legacy.generator.clamped());
}

#[test]
fn incompatible_combinations_are_rejected_with_an_actionable_message_and_override() {
    // Trait and engine mismatch on a species.
    let mut species = lavender();
    let before = species.traits.clone();
    let error = species
        .set_traits(traits::preset("xeric_succulent").unwrap().traits)
        .expect_err("a succulent trait set is not valid on the tuft engine");
    assert!(error.contains("not compatible"), "{error}");
    assert!(error.contains("tuft"), "{error}");
    assert!(error.contains("succulent"), "{error}");
    assert!(error.contains("advanced override"), "{error}");
    assert_eq!(
        species.traits, before,
        "rejected traits leave the species unchanged"
    );

    // Organ and engine mismatch: a spine organ module on the tuft species.
    let spine_def = builtin_organ_defs()
        .into_iter()
        .find(|def| def.kind == OrganKind::Spine)
        .expect("the organ library has a spine");
    let module = OrganModule::from_def(&spine_def, "test-spine");
    let mut with_spine = lavender();
    with_spine.generator.organs.push(module.clone());
    with_spine.organs.push(module);
    let error = with_spine
        .validate()
        .expect_err("a spine organ is not valid on the tuft engine");
    assert!(error.contains("test-spine"), "{error}");
    assert!(error.contains("Spine"), "{error}");
    assert!(error.contains("\"tuft\""), "{error}");
    assert!(
        error.contains("succulent"),
        "the message lists compatible engines: {error}"
    );
    assert!(error.contains("advanced override"), "{error}");

    // The advanced override accepts the same combination, survives a JSON
    // round trip, and can only be turned off once the conflict is gone.
    let mut overridden = with_spine.clone();
    overridden
        .set_advanced_override(true)
        .expect("override switches on");
    overridden
        .set_traits(traits::preset("xeric_succulent").unwrap().traits)
        .expect("override accepts an incompatible trait set");
    overridden
        .validate()
        .expect("override accepts the incompatible combination");
    let text = overridden.to_json().unwrap();
    assert!(text.contains("\"advanced_override\": true"));
    let restored = grove::tree::species::SpeciesFile::from_json(&text).unwrap();
    assert!(restored.advanced_override);
    assert_eq!(
        restored.traits.as_ref().map(|traits| traits.leaf_strategy),
        Some(LeafStrategy::Succulent)
    );
    restored.validate().expect("override round trips");
    assert!(lavender().set_advanced_override(false).is_ok());
    let mut stuck = overridden.clone();
    let error = stuck
        .set_advanced_override(false)
        .expect_err("override cannot be turned off while conflicts remain");
    assert!(error.contains("not compatible"), "{error}");
    assert!(
        stuck.advanced_override,
        "a failed switch leaves the override on"
    );

    // The authoring project applies the same rule and keeps old traits on error.
    let mut project = AuthoringProject::new("Lavender", lavender());
    let before = project.species.traits.clone();
    let error = project
        .apply_trait_preset("xeric_succulent")
        .expect_err("the project rejects an incompatible preset");
    assert!(error.contains("advanced override"), "{error}");
    assert_eq!(project.species.traits, before);
    project
        .set_advanced_override(true)
        .expect("project override on");
    project
        .apply_trait_preset("xeric_succulent")
        .expect("override accepts the preset");
    assert_eq!(
        project.species.effective_traits().leaf_strategy,
        LeafStrategy::Succulent
    );
    assert!(project.validate().is_ok());
    assert!(project.save_species().is_ok());
    assert!(project.species.advanced_override);
    let mut plain = AuthoringProject::new("Lavender", lavender());
    plain
        .apply_trait_preset("meadow_tuft")
        .expect("compatible preset applies");
    let saved = plain.save_species().expect("save species");
    assert_eq!(
        saved.traits.as_ref().map(|traits| traits.branching_habit),
        Some(BranchingHabit::Clumping)
    );
    assert!(plain.trait_compatibility_issues().is_empty());
}

#[test]
fn trait_tolerances_drive_ecosystem_placement() {
    let base = library::find("lavender").unwrap().species();
    let mut dry_traits = traits::preset("meadow_tuft").unwrap().traits;
    dry_traits.tolerances = EnvironmentalTolerances {
        moisture: [0.95, 1.0],
        light: NEUTRAL_LIGHT,
        ..EnvironmentalTolerances::default()
    };
    let mut dry_species = base.clone();
    dry_species.set_traits(dry_traits.clone()).unwrap();
    let entry = ForestSpecies::from_definition(dry_species.clone(), 1.0);
    assert_eq!(entry.moisture_range, [0.95, 1.0]);
    assert_eq!(
        entry.elevation_range,
        EnvironmentalTolerances::default().elevation
    );
    assert_eq!(entry.light_range, NEUTRAL_LIGHT);
    assert_ne!(NEUTRAL_MOISTURE, [0.95, 1.0]);

    let forest = |entry: ForestSpecies| ForestParams {
        count: 12,
        width: 24.0,
        depth: 24.0,
        species: vec![entry],
        ..ForestParams::default()
    };
    let dry_forest = forest(ForestSpecies::from_definition(dry_species, 1.0));
    let dry_placed = forest_scatter::instances(&dry_forest);
    assert!(
        dry_placed.is_empty(),
        "a species whose trait tolerances need wet soil is not placed on the neutral dry ground"
    );

    let mut neutral_traits = traits::preset("meadow_tuft").unwrap().traits;
    neutral_traits.tolerances = EnvironmentalTolerances::default();
    let mut neutral_species = base.clone();
    neutral_species.set_traits(neutral_traits).unwrap();
    let neutral_forest = forest(ForestSpecies::from_definition(neutral_species, 1.0));
    let neutral_placed = forest_scatter::instances(&neutral_forest);
    assert!(
        !neutral_placed.is_empty(),
        "the same species with neutral trait tolerances is placed"
    );

    // Authoring saves keep the same tolerances for ecosystem placement.
    let mut project = AuthoringProject::new("Lavender", base);
    let mut custom = traits::preset("meadow_tuft").unwrap().traits;
    custom.tolerances.moisture = [0.0, 0.3];
    custom.tolerances.elevation = [100.0, 900.0];
    project.set_traits(custom.clone()).unwrap();
    let saved = project.save_species().unwrap();
    assert_eq!(saved.traits.as_ref().unwrap().tolerances, custom.tolerances);
    let saved_entry = ForestSpecies::from_definition(saved, 1.0);
    assert_eq!(saved_entry.moisture_range, [0.0, 0.3]);
    assert_eq!(saved_entry.elevation_range, [100.0, 900.0]);
}

#[test]
fn trait_boundaries_are_validated_for_every_enum_variant() {
    // Every enum variant has a stable id that parses back and a non-empty label.
    for habit in BranchingHabit::ALL {
        assert_eq!(BranchingHabit::parse(habit.id()), Some(habit));
        assert!(!habit.label().is_empty());
    }
    for form in GrowthForm::ALL {
        assert_eq!(GrowthForm::parse(form.id()), Some(form));
        assert!(!form.label().is_empty());
        assert!(!form.allowed_engines().is_empty());
    }
    for leaf in LeafStrategy::ALL {
        assert_eq!(LeafStrategy::parse(leaf.id()), Some(leaf));
        assert!(!leaf.label().is_empty());
        assert!(!leaf.allowed_engines().is_empty());
    }
    for root in RootStrategy::ALL {
        assert_eq!(RootStrategy::parse(root.id()), Some(root));
        assert!(!root.label().is_empty());
        assert!(!root.allowed_engines().is_empty());
    }
    for structure in ReproductiveStructures::ALL {
        assert_eq!(
            ReproductiveStructures::parse(structure.id()),
            Some(structure)
        );
        assert!(!structure.label().is_empty());
        assert!(!structure.allowed_engines().is_empty());
    }
    for season in SeasonalBehaviour::ALL {
        assert_eq!(SeasonalBehaviour::parse(season.id()), Some(season));
        assert!(!season.label().is_empty());
    }
    assert!(BranchingHabit::parse("flying").is_none());
    assert!(GrowthForm::parse("").is_none());
    assert!(LeafStrategy::parse("BROADLEAF").is_none());
    assert!(RootStrategy::parse("tap-root").is_none());
    assert!(ReproductiveStructures::parse("flowers ").is_none());
    assert!(SeasonalBehaviour::parse("always").is_none());

    // Tolerance boundaries: neutral is valid, reversed or out-of-range ranges
    // are rejected, and non-finite numbers are rejected.
    let tolerances = EnvironmentalTolerances::default();
    tolerances.validate().unwrap();
    for bad in [
        [0.8, 0.2],
        [-0.1, 0.5],
        [0.0, 1.1],
        [f32::NAN, 0.5],
        [0.2, f32::INFINITY],
    ] {
        let mut broken = tolerances.clone();
        broken.moisture = bad;
        assert!(
            broken.validate().is_err(),
            "moisture {bad:?} must be rejected"
        );
        let traits = SpeciesTraits {
            tolerances: broken,
            ..SpeciesTraits::default()
        };
        assert!(traits.validate().is_err());
    }
    assert!(
        traits::preset("meadow_tuft")
            .unwrap()
            .traits
            .validate()
            .is_ok()
    );
    let mut reversed = tolerances.clone();
    reversed.min_temperature_c = 30.0;
    reversed.max_temperature_c = -10.0;
    assert!(reversed.validate().is_err());
    let mut extreme = tolerances.clone();
    extreme.elevation = [10.0, 6001.0];
    assert!(extreme.validate().is_err());
    let mut extreme_slope = tolerances;
    extreme_slope.slope = [0.0, 91.0];
    assert!(extreme_slope.validate().is_err());

    // Every enum variant can be applied to a generator without producing
    // non-finite or out-of-range settings.
    let base = lavender();
    let base_traits = base.effective_traits();
    let base_params = base.params();
    let apply = |mutate: &dyn Fn(&mut SpeciesTraits)| {
        let mut probe = base_params.clone();
        let mut edited = base_traits.clone();
        mutate(&mut edited);
        edited.validate().unwrap();
        edited.apply_to(&mut probe);
        assert_eq!(
            probe,
            probe.clone().clamped(),
            "traits leave invalid settings"
        );
    };
    for habit in BranchingHabit::ALL {
        apply(&|traits| traits.branching_habit = habit);
    }
    for leaf in LeafStrategy::ALL {
        apply(&|traits| traits.leaf_strategy = leaf);
    }
    for root in RootStrategy::ALL {
        apply(&|traits| traits.root_strategy = root);
    }
    for structure in ReproductiveStructures::ALL {
        apply(&|traits| traits.reproduction = structure);
    }
    for season in SeasonalBehaviour::ALL {
        apply(&|traits| traits.seasonal = season);
    }
    for form in GrowthForm::ALL {
        apply(&|traits| traits.growth_form = form);
    }

    // Engine boundary: every organ kind is allowed on at least one real engine
    // and rejected on at least one real engine, so no rule table row is empty
    // or universal.
    let engine_ids: BTreeSet<&str> = grove::tree::morphology::engines()
        .iter()
        .map(|engine| engine.id())
        .collect();
    for kind in OrganKind::ALL {
        let allowed = traits::organ_allowed_engines(kind);
        assert!(!allowed.is_empty(), "{kind:?} has no engine");
        for engine in allowed {
            assert!(
                engine_ids.contains(engine),
                "{kind:?} lists unknown engine {engine}"
            );
        }
        let universal = matches!(
            kind,
            OrganKind::Stem | OrganKind::SimpleLeaf | OrganKind::Bark | OrganKind::SurfaceDetail
        );
        if universal {
            assert_eq!(allowed.len(), engine_ids.len());
        } else {
            assert!(
                allowed.len() < engine_ids.len(),
                "{kind:?} is allowed on every engine, so it cannot be rejected"
            );
        }
    }
    // Every built-in species carries traits that validate and match its engine.
    for entry in library::all() {
        let species = entry.species();
        let stored = species
            .traits
            .as_ref()
            .unwrap_or_else(|| panic!("{} has no traits", entry.id));
        stored.validate().unwrap();
        assert!(
            traits::validate_compatibility(
                &species.morphology.engine,
                stored,
                &species.organs,
                false
            )
            .is_ok(),
            "{} traits rejected on {}",
            entry.id,
            species.morphology.engine
        );
        assert_eq!(
            species.morphology.engine,
            GraphEngine::for_form(species.form).id()
        );
        let _ = species.descriptor();
    }
}
