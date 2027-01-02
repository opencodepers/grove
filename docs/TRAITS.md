# Reusable species traits

Pass 9 item 4 adds one trait system that every species file, plant engine and
ecosystem placement pass shares. `src/tree/traits.rs` defines `SpeciesTraits`:
seven reusable trait groups, ten named presets that can be applied across
species and engines, engine and organ compatibility rules with an explicit
advanced override, generation effects and ecosystem placement from the
tolerances.

## The seven trait groups

| Trait group | Field | Values |
| --- | --- | --- |
| Branching habit | `branching_habit` | `single_stem`, `multi_stem`, `clumping`, `spreading`, `climbing`, `rhizomatous`, `floating`, `colonial` |
| Growth form | `growth_form` | `tree`, `shrub`, `grass`, `herb`, `rosette`, `fern`, `succulent`, `cactus`, `vine`, `rhizome`, `aquatic`, `colony` |
| Leaf strategy | `leaf_strategy` | `broadleaf_deciduous`, `broadleaf_evergreen`, `needle_evergreen`, `scale_evergreen`, `grass_blade`, `frond`, `succulent`, `floating`, `leafless` |
| Root strategy | `root_strategy` | `taproot`, `fibrous`, `shallow`, `rhizome`, `stolon`, `adventitious`, `floating`, `rootless` |
| Reproductive structures | `reproduction` | `flowers`, `catkins`, `cones`, `spores`, `seed_heads`, `fruit`, `vegetative` |
| Environmental tolerances | `tolerances` | elevation, slope, moisture and light ranges, frost hardiness, drought tolerance, minimum and maximum temperature |
| Seasonal behaviour | `seasonal` | `deciduous`, `evergreen`, `winter_dormant`, `summer_dormant`, `annual` |

Every enum has a stable snake_case id, `ALL`, `label()`, `parse()` and a
`allowed_engines()` table. `EnvironmentalTolerances::validate` checks ordered
ranges, finite numbers and the elevation, slope, moisture, light and
temperature bounds.

## Reusable presets

`traits::presets()` returns ten named presets. Each one lists the engines it
is compatible with and can be applied to any species in those engines.

| Preset | Engines | Summary |
| --- | --- | --- |
| `woodland_tree` | `tree`, `forms` | Single trunk, broad deciduous crown, taproot, spring flowers, dry-neutral soil. |
| `evergreen_woody` | `tree`, `forms` | Multi-stem or single trunk with leathery evergreen leaves; reused by trees and shrubs. |
| `meadow_tuft` | `tuft`, `forms` | Clumping grass blades, fibrous roots, seed heads, winter dormant. |
| `woodland_fern` | `frond`, `forms` | Rhizome crown, arching fronds, spores, shade and moist soil. |
| `rosette_herb` | `rosette`, `tuft`, `forms` | Low spreading rosette or tuft, taproot, insect flowers; reused by rosette and tuft species. |
| `xeric_succulent` | `succulent`, `forms` | Thick water-storing leaves, shallow roots, dry sun, drought tolerant. |
| `climbing_vine` | `vine`, `forms` | Climbing stems, adventitious roots, broad leaves, fruit. |
| `wetland_aquatic` | `aquatic`, `forms` | Floating or emergent leaves, floating roots, still fresh water. |
| `ground_colony` | `colony`, `forms` | Low colonial mat, leafless, rootless, spores, shade tolerant. |
| `rhizome_spreader` | `rhizome`, `forms` | Creeping rhizomes, basal leaves, spring flowers, moist shade. |

`traits::presets_for_engine(engine_id)` filters the list for the current
engine. Every one of the ten morphology engines is covered by at least one
preset.

## Compatibility rules and advanced override

`traits::compatibility_issues(engine_id, traits, organs)` checks:

- the branching habit, growth form, leaf strategy, root strategy and
  reproductive structure tables against the engine id;
- every attached organ module's kind against `organ_allowed_engines(kind)`.

An incompatible combination returns a message that names the trait or organ,
the engine, the engines that accept it, and the ways out:

```
Organ "test-spine" (Spine) is not compatible with the "tuft" engine.
It works on: succulent, forms. Change the trait, move the organ to a
compatible engine, or turn on the advanced override.
```

`SpeciesFile::set_traits` rejects an incompatible trait set and leaves the
species unchanged. `validate_species` rejects incompatible trait and organ
combinations on save, load and species validation. The species field
`advanced_override` (default `false`, written to JSON only when `true`) accepts
the combination as an explicit expert choice. Turning it off is rejected while
a conflict is still present. `AuthoringProject::apply_trait_preset`,
`set_traits` and `set_advanced_override` apply the same rule and keep the old
traits on error.

## Generation effects

`SpeciesTraits::apply_to(params)` runs inside `SpeciesFile::params()`, so the
viewport, software preview, thumbnails, forest scatter and exports all use the
same trait-applied generator settings.

- Branching habit changes stem count, spread, droop, curve, height, root flare
  and leaf spread.
- Leaf strategy changes the evergreen flag, leaf aspect, leaf size and leaf
  density or fill.
- Root strategy changes the root flare multiplier and the root system spread,
  depth and lateral or tap counts; a rootless strategy turns roots off.
- Reproduction changes the bloom tint and, for cones, spores and seed heads,
  leaf size or density.
- Seasonal behaviour sets the evergreen flag and leaf density or leaf size,
  and has the last word on leaf persistence.

Root strategy also changes `root_flare`, so the effect on the bark mesh is
visible with roots off.

## Ecosystem placement

The trait tolerances are copied into the `ForestSpecies` ranges when a species
definition enters the forest (`ForestSpecies::from_definition`), falling back
to the descriptor tolerance block for older files without traits.
`EcosystemField` already sorts mixed forests by those ranges, so a species
whose traits need wet soil is not placed on neutral dry ground while the same
species with neutral tolerances is placed. `SpeciesFile::set_traits` also keeps
the descriptor `tolerances` block in step with the trait tolerances.

## Species files

`SpeciesFile.traits` is an optional trait block and
`SpeciesFile.advanced_override` is the override flag. New species from the live
plant and all 58 built-in species carry traits inferred from the form,
evergreen flag and builder name. Older files without the block load as `None`,
validate and keep their stored generator settings unchanged; the inferred
traits are still available through `effective_traits()`. The trait block is
also part of the composed descriptor view, so descriptor JSON round trips keep
it.

## UI

The **Authoring workspace** Species Studio tab shows a **Traits** row with a
preset dropdown filtered to the current engine, an **Advanced override**
checkbox, the one-line trait summary and the compatibility state. Applying a
preset or changing the override refreshes the live plant, graph, preview and
status line. The `--authoring-tab studio --authoring-demo` render flag and the
`?window=authoring&authoring-tab=studio&authoring-demo=1` review URL show the
same row.

## Proof

- `tests/traits.rs`:
  `every_preset_is_reusable_and_compatible_with_its_engines`,
  `trait_groups_affect_generation_and_survive_species_file_round_trips`,
  `incompatible_combinations_are_rejected_with_an_actionable_message_and_override`,
  `trait_tolerances_drive_ecosystem_placement` and
  `trait_boundaries_are_validated_for_every_enum_variant`.
- `traits::traits_smoke_report()` and the wasm export
  `grove_traits_smoke_test()`; `tests/browser_species_smoke.mjs` checks the
  report in Chromium.
- `tests/authoring.rs` walks the authoring workflow on a sample species of all
  ten engines using an organ that fits each engine.
- Shots: `authoring-studio-*` and `browser-authoring-studio-*` in
  `docs/shots/quality/README.md`.

## Limits

- Presets set the seven trait groups only. Materials, variation and the
  generator keys outside the trait mapping stay on the species.
- Organ compatibility is checked on module save and species validation, not
  inside `PlantGraph::attach_modules`, so low-level graph tests can still
  attach any module to inspect host rules.
- Ecosystem placement from trait tolerances applies to Forest mode species
  entries; the Authoring Ecosystem Designer list is a manual placement list
  that keeps the same species definition.
