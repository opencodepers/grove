# Universal vegetation architecture (0.24.0)

Pass 8 adds the shared foundation that Grove's vegetation system builds on:

1. a morphology-neutral, versioned plant graph;
2. a composable organ library with reusable generators and attachment rules;
3. validated, versioned, data-driven species descriptors.

The next two ROADMAP items under **Later > Universal vegetation architecture**
(specialised morphology engines, and unified plant-authoring workspaces) are
not part of 0.24.0.

## 1. Morphology-neutral plant graph

Source: `src/tree/plant_graph.rs`. Engines fill it in `src/tree/generator.rs`
and `src/tree/forms.rs`.

`PlantGraph` is version 1 (`PLANT_GRAPH_VERSION = 1`) and holds:

| Field | Contents |
| --- | --- |
| `version` | Graph format version (1). Version 0 drafts migrate to 1 on load. |
| `engine` | `branching_tree` (serde alias `tree`) or `plant_forms` (serde alias `forms`). |
| `form` | Plant form name: `tree`, `grass`, `fern`, `flower`, `rosette`, `climber`, `palm`, `shrub` and the other forms. |
| `axes` | Axes of kind `trunk`, `branch`, `stem`, `root`, `frond`, `blade` or `runner`, with level, parent axis, seeded spine points, radii and segments. |
| `branch_links` | Branching relationships between axes (parent axis and segment, child axis, branch angle, order). |
| `organs` | Organ attachments: organ kind, library organ id, host axis/segment and position, attachment point, orientation, scale, material slot, colour and variation seed. |
| `surfaces` | Named plant surfaces such as `surface:<owner>:bark`, `:leaf`, `:petal`, `:fruit`. |
| `growth` | Growth state: growth amount, stage, age, vigour and season. |
| `traits` | Typed plant traits (booleans, numbers, strings and strings lists) such as form, leaf shape, evergreen, lifespan, spread, trunk height and base radius. Tree graphs also carry `levels` and `stems`; non-tree graphs omit those tree-only names. |
| `segments` | Stored inside each axis; every segment has its own stable id, start/end points, radii and length. |

**Stable element IDs.** IDs use the owning engine and a deterministic index, so
they survive regeneration and round-trips for a fixed seed and parameter set:

- `axis:<owner>:<n>`
- `seg:<owner>:<axis>:<n>`
- `branch:<owner>:<n>`
- `organ:<owner>:<kind>:<n>`
- `surface:<owner>:<part>`

**Two structurally different engines.** The branching tree engine builds a trunk
and recursive branch levels from tubes; the plant forms engine builds grass
tufts, rosettes, ferns, flowers, climbers and palms from ribbons, cards, blooms
and roots. Both call `PlantGraph::from_seeds` (or `build_plant_graph`) and
expose `plant_graph_for(params)`. `graph_from_structure` in each engine keeps
topology and growth data separate from the render mesh. `append_organ_meshes`
and `append_organ_meshes_grown` add geometry only for extra organ modules, so a
plant with no extra modules produces the same mesh as before.

**Round-trip and migration.** `PlantGraph::from_json` migrates an old graph (a
missing version or version 0 draft) and validates it. `SceneFile`, `SpeciesFile`
and `PresetFile` carry `plant_graph: Option<PlantGraph>` (omitted when `None`),
and their `to_json`/`from_json` ensure and migrate it:

- a new scene, species or preset embeds the graph;
- an old file with no graph loads with its shape, materials and scene settings
  unchanged, then rebuilds the graph from those saved parameters;
- old species files (version 1 or unversioned) also migrate descriptor blocks on
  load and are rewritten as version 2 only when saved.

`PartialEq` for the three file types compares authored fields and treats the
graph as a generated cache; compare `.plant_graph` explicitly when testing it
(see `tests/plant_architecture.rs`).

**Desktop and browser access.** Open **Window > Plant architecture** and use the
**Plant graph** tab to see counts (axes, segments, branch links, organs,
surfaces), growth stage, sample stable IDs, traits and organ counts by kind.
**Rebuild graph**, **Validate graph** and **Export graph JSON** write the graph
JSON into the export folder. The browser review URL is
`?window=plant-arch&plant-arch-tab=graph&organ-demo=1`; desktop review flags are
`--plant-arch`, `--plant-arch-tab graph`, `--organ-demo`.

Proof: `tests/plant_architecture.rs::two_engines_use_the_graph_with_stable_ids_and_separate_meshes`
and `graphs_round_trip_through_scenes_species_and_presets_and_migrate_old_files`;
wasm export `grove_plant_graph_smoke_test()`.

## 2. Composable organ library

Source: `src/tree/organs.rs`, wired through `TreeParams.organs` in
`src/tree/model.rs`, both morphology engines, the scene/species/preset formats,
the exporter and the Plant architecture window.

**Kinds and definitions.** `OrganKind` has 23 kinds and `builtin_organ_defs()`
ships 23 definitions:

| Organ kind | Built-in definition id | Default slot | Compatible hosts | Geometry rule |
| --- | --- | --- | --- | --- |
| Trunk | `trunk.woody` | bark | trunk | tapered bark tube with base flare |
| Stem | `stem.herbaceous` | bark | stem, any axis | tapered tube |
| Branch | `branch.forked` | bark | trunk, branch, stem | tapered tube |
| Root | `root.tap` | bark | root, trunk | tapered root tube |
| Simple leaf | `leaf.simple` | leaf | branch, stem, trunk, frond | single leaf blade |
| Compound leaf | `leaf.compound` | leaf | branch, stem, frond | rachis with leaflets |
| Needle | `needle.fascicle` | leaf | branch, stem, trunk | slender needle blades |
| Scale | `scale.overlapping` | leaf | stem, branch, trunk | short scale blades |
| Grass blade | `blade.grass` | leaf | stem, any axis | curved ribbon blade |
| Frond | `frond.pinnate` | leaf | stem, trunk, frond | rachis with pinnae |
| Flower | `flower.radial` | petal | branch, stem, trunk | cupped petals and stamen |
| Petal | `petal.free` | petal | branch, stem, trunk | single cupped petal |
| Inflorescence | `inflorescence.spike` | petal | stem, branch, trunk | spike of small blooms |
| Fruit | `fruit.berry` | fruit | branch, stem | fleshy ellipsoid |
| Cone | `cone.scaled` | leaf | branch, stem | layered cone scales |
| Seed head | `seedhead.plume` | leaf | stem, branch | spike with plume tips |
| Thorn | `thorn.woody` | bark | trunk, branch, stem | sharp woody cone |
| Spine | `spine.stiff` | bark | trunk, branch, stem, frond | slender sharp spine |
| Tendril | `tendril.coil` | leaf | stem, branch, frond | coiled slender tube |
| Rhizome | `rhizome.creeping` | bark | root, trunk, stem | underground creeping tube |
| Stolon | `stolon.runner` | bark | stem, trunk | ground-level runner tube |
| Bark | `bark.plates` | bark | surface, trunk, branch, stem, frond | bark shader pattern and relief |
| Surface detail | `surface.lenticel` | bark | surface, trunk, branch, stem, frond | raised bark bumps and lenticels |

**Own parameters.** `OrganParams` gives every module its own `size` (metres),
`width` (metres), `count`, `parts` (petals, leaflets, cone scales, spike
kernels), `angle_degrees`, `droop`, `color`, `variation` and `seed`. `OrganDef`
also carries `variation`, `material_slots`, a geometry rule description and the
default `AttachmentRule`.

**Attachment rules.** `AttachmentRule` selects compatible `hosts`
(`any_axis`, `trunk`, `branch`, `stem`, `frond`, `root`, `surface`), a
`distribution` (`even`, `spiral`, `base`, `terminal`, `surface`, `random`),
`min_level`/`max_level`, and an optional named surface. `accepts_host` rejects
incompatible hosts. `OrganModule` is the editable instance stored on a plant:
stable instance `id`, library `organ` id, parameters, material slot, optional
attachment override, `enabled` flag and display name. `OrganModule::clamped`
clamps values to safe ranges; `validate_module` reports unknown ids, wrong
hosts, bad slots or parameters.

**Reuse, editing, save/load and export.** The same module list is used by the
branching tree engine (for example oak) and the plant forms engine (for example
grass and fern), and by custom species. Extra organ modules generate real
triangles appended to the leaf mesh at LOD 0 and 1 (skipped at LOD 2 and
above). Modules round-trip in scenes, species and presets, and their geometry
reaches the software renderer, viewport and GLB/OBJ export. In the Organ
library tab, attach a library organ with **+ Attach**, toggle it on or off,
adjust parameters and **Remove** it; the plant and graph rebuild.

Review URL: `?window=plant-arch&plant-arch-tab=organs&organ-demo=1`; desktop
flags: `--plant-arch-tab organs --organ-demo`. The demo attaches a radial
flower, a berry fruit and a surface detail module.

Proof:
`tests/plant_architecture.rs::organ_library_is_reused_across_species_and_engines_and_edits_save_export`;
wasm export `grove_organ_library_smoke_test()` (23 definitions, 23 kinds, all
with real sample geometry).

## 3. Data-driven species definitions

Source: `src/tree/species_def.rs`, with `SpeciesFile` in `src/tree/species.rs`
and built-ins in `src/tree/library.rs`. `SPECIES_VERSION = 2`.

**Descriptor blocks.** A species file is one JSON object with the shared format
used by built-in and custom species. `SpeciesFile` serializes these fields:

```json
{
  "version": 2,
  "name": "Garden bluebell",
  "form": "flower",
  "seed": { "mode": "fixed", "value": 5544 },
  "variation": { "amount": 0.35, "seed": 5544, "...": "legacy variation fields" },
  "generator": { "trunk_height": 1.08, "organs": [ { "...": "OrganModule" } ], "...": "TreeParams" },
  "materials": { "bark_color": [0.26, 0.32, 0.26], "leaf_color": [0.32, 0.46, 0.5], "...": "Materials" },
  "season": "Summer",
  "season_amount": 1.0,
  "stage": "Mature",
  "stage_blend": 0.0,
  "lifespan": 5.0,
  "growth_rate": 1.4,
  "age": null,
  "id": "garden-bluebell",
  "morphology": {
    "engine": "forms",
    "builder": "ground_mat_custom",
    "form": "flower",
    "notes": ""
  },
  "organs": [ { "...": "OrganModule" } ],
  "parameter_ranges": {
    "trunk_height": { "min": 0.7, "max": 1.5 },
    "trunk_radius": { "min": 0.8, "max": 1.2 },
    "crown_spread": { "min": 0.7, "max": 1.3 },
    "foliage_size": { "min": 0.7, "max": 1.3 },
    "leaf_color": { "min": -0.2, "max": 0.2 },
    "lean": { "min": -0.1, "max": 0.1 },
    "twist": { "min": -0.15, "max": 0.15 },
    "mutation": { "min": 0.0, "max": 0.2 }
  },
  "tolerances": {
    "elevation": [-1000.0, 1000.0],
    "slope": [0.0, 90.0],
    "moisture": [0.0, 1.0],
    "light": [0.0, 1.0],
    "frost_hardy": true,
    "drought_tolerant": false,
    "min_temperature_c": -10.0,
    "max_temperature_c": 35.0
  },
  "growth": {
    "lifespan": 5.0,
    "growth_rate": 1.4,
    "vigour": 1.0,
    "apical_dominance": 0.65,
    "sprouting": true
  },
  "phenology": {
    "deciduous": true,
    "leaf_out_month": 3,
    "leaf_drop_month": 11,
    "flowering_month": 5,
    "fruiting_month": 9,
    "autumn_color": [0.62, 0.52, 0.22]
  },
  "plant_graph": { "version": 1, "engine": "plant_forms", "...": "PlantGraph" }
}
```

(The sketch omits the full legacy `variation`, `TreeParams`, `Materials`,
`OrganModule` and `PlantGraph` fields; real files are written by
`SpeciesFile::to_json`. Trees carry all 10 parameter ranges; non-tree forms
omit the two tree-only ranges `branch_angle` and `branch_count` so their files
keep only fields for their form. `ParameterRanges::ranges()` still reports 10
entries with neutral branch defaults for the UI and validation.)

**Validation.** `validate_species(&species)` checks, with clear messages:

- version is the current `SPECIES_VERSION` (newer or zero versions are rejected);
- `id` is a non-empty lowercase slug (`[a-z0-9-]`, no leading/trailing hyphen);
- `morphology.engine` matches the form (`tree` for trees, `forms` otherwise),
  `morphology.form` equals `form`, and the builder is non-empty;
- every organ module has a known library id, a compatible host rule, a valid
  material slot (`leaf`, `bark`, `petal`, `fruit`) and finite clamped parameters;
- `generator.organs` equals the descriptor `organs` list;
- every parameter range is finite with `min <= max` (trees carry all 10;
  non-tree species omit the tree-only `branch_angle` and `branch_count`);
- tolerances are ordered pairs with elevation in -1500..6000 m, slope 0..90,
  moisture and light 0..1 and finite temperatures;
- growth lifespan and rate are finite and positive, vigour and apical dominance
  are 0..1;
- phenology months are 1..12 and the autumn colour is finite;
- `plant_graph` is present, valid and has a non-empty segment set.

**Migration, not rewriting.** `migrate_species` fills missing descriptor blocks
from the legacy fields: `morphology` from `form` and the engine builder,
`id` from the name, `organs` from `generator.organs`, `parameter_ranges` from
`variation`, `growth` from `lifespan`/`growth_rate`, `tolerances` and
`phenology` defaults, and `plant_graph` from the generator. Version 1,
unversioned and partial species all pass through this path in `from_json`.
Existing example species files under `examples/species/` are version 1 and stay
untouched on disk; they load, validate and round-trip through the migration.
All 44 built-in library species are version 2 with the same blocks, validate
through `validate_species`, and round-trip through
`descriptor_of`/`from_descriptor`.

**Custom species workflow (desktop and browser).** Open **Window > Plant
architecture > Species descriptor**. Type a name and click **Create + save** to
snapshot the current plant (parameters, organ modules, materials and graph) as a
custom species with a custom morphology builder (`*_custom`). The saved list
shows each custom species with its organ count and id and a **Reopen** button.
Edit the phenology fields, tolerance and growth values, then **Save descriptor
changes**, **Apply to plant**, **Copy share JSON**, or **Use in mixed forest**
to replace the scene with a mixed forest containing oak and the custom species.
Desktop saves `<id>.species.json` in `grove_species/`; the browser saves the
same JSON in `localStorage` under `grove_custom_species_v2`. Saving, listing,
loading and sharing use `save_custom_species`, `list_custom_species`,
`load_custom_species`, `species_from_descriptor_json` and
`custom_forest_species`; no Rust source changes are needed to add a species.

**CLI.** Custom species files use the same commands as built-ins:

```text
grove species list
grove species save garden-bluebell.species.json --species-library bluebell --name "Garden bluebell"
grove species save mixed-tree.species.json --scene scene.json
grove new --species garden-bluebell.species.json --out garden.json
grove export garden-bluebell.species.json --format glb --out garden.glb
grove export oak.species.json --forest --forest-species grove_species/garden-bluebell.species.json:40 --out mixed.glb
grove new --forest-species oak.species.json:60 --forest-species grove_species/garden-bluebell.species.json:40 --out mixed.json
```

`grove species list` scans `grove_species/` (or `--dir DIR`) and lists saved
custom species beside the built-in presets. `--forest-species FILE[:SHARE]`
mixes any saved species file with built-ins; shares are normalised.

**Browser and desktop review state.**

- `?window=plant-arch&plant-arch-tab=species&organ-demo=1&custom-species-demo=1&custom-species-name=Garden+bluebell`
  creates and saves the custom species; add `&mixed-forest=1` to place it in
  the mixed forest.
- Desktop `render_ui` flags: `--plant-arch-tab species --organ-demo
  --custom-species-demo [--mixed-forest-demo]`.
- The browser build exposes the proof reports as wasm exports:
  `grove_plant_graph_smoke_test()`, `grove_organ_library_smoke_test()` and
  `grove_species_descriptor_smoke_test()`.

Proof:
`tests/plant_architecture.rs::every_builtin_and_custom_species_uses_the_validated_descriptor_format`,
`custom_species_is_created_saved_reopened_shared_and_used_in_mixed_ecosystem`
and `descriptor_defaults_cover_morphology_ranges_tolerances_growth_phenology`;
browser smoke `tests/browser_plant_arch_smoke.mjs`.

## Review URLs, flags and screenshots

| Item | Browser review URL | Desktop `render_ui` flags |
| --- | --- | --- |
| Plant graph | `?window=plant-arch&plant-arch-tab=graph&organ-demo=1` | `--plant-arch-tab graph --organ-demo` |
| Organ library | `?window=plant-arch&plant-arch-tab=organs&organ-demo=1` | `--plant-arch-tab organs --organ-demo` |
| Species descriptor | `?window=plant-arch&plant-arch-tab=species&organ-demo=1&custom-species-demo=1&custom-species-name=Garden+bluebell` | `--plant-arch-tab species --organ-demo --custom-species-demo` |

All shots are in `docs/shots/quality/`: desktop `plant-graph-*`,
`organ-library-*`, `species-descriptor-*`; browser `browser-plant-graph-*`,
`browser-organ-library-*`, `browser-species-descriptor-*`, each at 1440x900
and 1280x800 in Light and Dark. See `docs/shots/quality/README.md`.

## Limits in 0.24.0

- **Next two ROADMAP items not done.** Specialised morphology engines (the
  dedicated cactus/succulent, vine, aquatic, moss and lichen builders and the
  documented engine interface) and unified plant-authoring workspaces (Species
  Studio, Plant Designer, Procedural Graph, Custom Organ Builder, Ecosystem
  Designer with shared undo/redo) remain for the next batch. The two engines on
  the graph today are the branching tree engine and the existing plant forms
  engine.
- **Graph is output topology, not a growth simulator.** It stores the axes,
  segments, branch links, organs, surfaces, growth state and traits produced by
  an engine plus attached organ modules. It does not yet run its own apical
  growth simulation, and the branch editor, leaf mesh editor, sculpt tool and
  wind zones still edit engine structures/meshes rather than graph elements.
- **Organ LODs.** Extra organ geometry is generated at LOD 0 and 1; lower LODs
  keep the base engine mesh.
- **File size.** The embedded graph is generated cache data. It is compact for
  small plants (about 47 KB for the Garden bluebell demo) and can be several
  megabytes for dense trees with thousands of leaf organs; it is rebuilt from
  parameters when absent.
- **Custom species storage.** Custom species stay in the desktop
  `grove_species/` folder or the browser origin's `localStorage`. There is no
  cloud sync or cross-device catalogue, and no dedicated CLI editor for
  individual descriptor blocks (edit them in the Plant architecture window or in
  the JSON, then validate on load).
- **Validation scope.** Validation checks the descriptor structure, ranges and
  organ compatibility; it does not prove ecological fitness or tune parameter
  ranges to a specific real-world species. Custom species use the existing
  branch/forms engines and cannot add new geometry code without source changes.

## Evidence

- `tests/plant_architecture.rs`: 6 proof tests covering the two-engine graph,
  stable ids, separate meshes, organ geometry, scene/species/preset round-trip
  and old-file migration, organ reuse across oak, grass and fern with editing,
  save/load and GLB export, built-in and custom descriptor validation and
  round-trip, the full custom-species create/save/reopen/share/mixed-ecosystem
  workflow, and descriptor defaults.
- Unit tests in `src/tree/organs.rs`, `src/tree/plant_graph.rs` and
  `src/tree/species_def.rs`.
- Wasm exports in `src/web.rs` and browser smoke
  `tests/browser_plant_arch_smoke.mjs` (three wasm reports, three review URLs
  and browser `localStorage` persistence).
- Desktop and browser screenshots in `docs/shots/quality/` (12 desktop and 12
  browser images).
