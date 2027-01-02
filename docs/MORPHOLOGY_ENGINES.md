# Morphology engines

Grove builds plants with specialised morphology engines. Each engine owns one
or more plant forms and grows its own structure from the generator settings
and the seed. No engine pushes its form through the generic branching tree
algorithm. All engines feed the same plant graph, persistence, preview and
export pipeline.

The engine interface lives in [`src/tree/morphology.rs`](../src/tree/morphology.rs).
The engine builders live in [`src/tree/forms/engines/`](../src/tree/forms/engines).
The branching tree engine is the existing tree generator in
[`src/tree/generator.rs`](../src/tree/generator.rs), registered behind the same
interface.

## The interface

```rust
pub struct MorphologyEngine {
    /// Envelope id stored on graphs and species descriptors.
    pub engine: GraphEngine,
    /// Stable builder name written into species descriptors.
    pub builder: &'static str,
    /// Plant forms this engine owns.
    pub forms: &'static [PlantForm],
    /// What structure the engine grows, in one sentence.
    pub structure: &'static str,
    /// Library species that best shows the engine.
    pub sample_species: &'static str,
    /// Build the plant graph from the generator settings and a growth amount
    /// (0 sapling to 1 full grown). The graph never reads a render mesh.
    pub build_graph: fn(&TreeParams, f32) -> PlantGraph,
    /// Build up to `count` levels of detail, LOD 0 first.
    pub build_lods: fn(&TreeParams, u32, f32) -> Vec<TreeMesh>,
}
```

The module exposes:

- `engines()`: the registry, in display order.
- `engine_for_form(form)`: the engine that owns a plant form.
- `engine_by_id(id)`: lookup by engine id.
- `build_engine_graph(params, growth)`: build the plant graph with the
  form's engine.
- `build_engine_lods(params, count, growth)`: build LOD meshes with the
  form's engine.
- `mesh_fingerprint(mesh)`: stable geometry hash for the proof tests.
- `morphology_smoke_report()`: JSON proof that runs on desktop, CLI and in
  the browser build (`grove_morphology_engines_smoke_test`).

`MorphologyEngine::report_json()` returns the engine's id, label, builder,
forms, structure, sample species, graph stats (axes, segments, organ kinds,
traits), mesh stats (triangles, bark/leaf triangles, height) and a `valid`
flag that is true when the graph validates and the mesh has real geometry.

### Engine contract

Every engine must:

1. Own at least one `PlantForm`. `GraphEngine::for_form(form)` and
   `engine_for_form(form)` must return the same engine for every form.
2. Build a valid, non-empty `PlantGraph` whose `engine` equals its own
   envelope and whose `form` matches the plant form. Graphs carry topology,
   organs, surfaces, growth state and traits; they never read render meshes.
3. Keep element ids stable: the same parameters and seed give the same graph
   JSON and the same mesh fingerprint.
4. Take the seed and the variation settings: a different seed changes the
   mesh, and the same variation applied twice gives the same mesh, different
   from the base.
5. Produce real geometry with a distinct structure (not only a different
   colour or name): bark/woody tubes, leaf or flesh geometry, blooms or
   spores, and non-zero height.
6. Work at every LOD and at sapling and mature growth.
7. Persist and export: graph JSON round trip, species file round trip with
   `morphology.engine` and `plant_graph.engine` equal to the engine id,
   glTF and OBJ export.

### Shared form structure

The form engines fill one shared structure in `src/tree/forms.rs` and the
same pipeline turns it into meshes, graph and LODs:

- `FormTube`: woody or herbaceous bark tube (spine, radii, sides, sway,
  parent). Feeds the bark mesh, the skeleton and the graph axes.
- `FormRibbon`: flat leaf, strap, pad or runner ribbon with per-point widths
  and a vertex-colour tint.
- `FormCard`: leaf or scale card placed with a normal and long axis, with
  seeded jitter, roll, pitch and a leaf-atlas cell.
- `FormFlesh`: solid non-bark body swept in the leaf material: cactus
  columns, thick succulent leaves, cattail heads, moss shoots and lichen
  cups. Flesh tubes keep their tint in the vertex colours, become graph axes
  like bark tubes, and take the leaf material and season response.
- `Bloom`: solid flower built from cupped petals and a stamen column
  (`src/tree/flower.rs`), appended into the leaf mesh.
- `FormStructure.roots`: the fibrous or full root system from
  `src/tree/roots.rs`, chosen per form.

`graph_from_structure` turns the structure into a `PlantGraph` with the
engine from `GraphEngine::for_form(form)`, axis kinds from the form
(`Trunk`, `Stem`, `Branch`, `Frond`, `Runner`, `Blade`, `Root`), organ seeds
for ribbons/cards/blooms and extra organ modules attached to axes.

## Engine list

| Engine id | Builder | Forms | Sample species | Structure |
| --- | --- | --- | --- | --- |
| `tree` | `branching_tree` | Tree | Blackthorn | Recursive woody trunk and branch tubes from a seed; multi-stem shrubs use several trunks with low branching. |
| `tuft` | `tuft_blades` | Grass, Herb | Lavender | A sheaf of curved blades from one base: grass ribbons with seed heads, or herb stems with narrow leaves and flower spikes. |
| `rosette` | `rosette_rings` | Rosette | Dandelion | Whorls of radiating leaf ribbons around a low crown with central flower stalks and composite blooms. |
| `frond` | `frond_rachis` | Fern | Bracken | Arching rachis tubes with paired leaflets along each side; fronds unroll from a root crown and differ by species. |
| `succulent` | `segmented_succulent` | Succulent | Saguaro | Fleshy ribbed bodies in leaf material: segmented cactus columns with arms and spines, or thick toothed leaves in a spiral. |
| `vine` | `twining_vine` | Climber, Vine | Grape vine | Twining stems that wind around a support and reach out at the top, or tendril vines with a woody twist and hanging clusters. |
| `rhizome` | `rhizome_runners` | Rhizome | Lily of the valley | A horizontal runner axis near the ground with spaced upright shoots, paired leaves and flower stalks at the nodes. |
| `aquatic` | `aquatic_wetland` | Aquatic | Water lily | Floating pads on underwater stems with lifted blooms, or emergent wetland stalks with strap leaves and cylindrical heads. |
| `colony` | `moss_lichen_colony` | Colony | Moss cushion | A low cushion covered in many small shoots or crust lobes, with sporophyte stalks for moss or apothecia cups for lichen. |
| `forms` | `plant_forms` | Bush, Palm, Shrub, Ground, Flower | Hawthorn | The original form builders kept for existing species: bush canes, palm crowns, woody shrubs, ground mats and flower stems. |

### What each engine does

**Branching tree (`tree`).** The existing branching generator: a trunk tube
with recursive branch levels, level curves, bend and taper, zones, forces,
pruning, knots and roots. `stems` above one grows a multi-stem woody shrub
such as blackthorn. Leaves are cards or real leaf meshes with needles,
scales, fronds or compound shapes. Species builder: `branching_tree`.

**Tuft (`tuft`).** Grass and herbaceous tufts share one base rule: many
curved blades rise from one crown with seeded arch, splay and narrow widths.
`Grass` calls the meadow grass builder, whose species builder `blue_fescue`
switches to a low blue-green dome of very fine needle blades with short
sheaths and no seed stalks. `Herb` grows slender upright stems in a loose
tuft, opposite pairs of narrow leaf cards and a spike of small blooms at
every stem top (`lavender`).

**Rosette (`rosette`).** One low collar crown holds two staggered rings of
long radiating leaf ribbons. Ribbon widths pinch on alternate steps, which
gives the toothed dandelion outline in the silhouette. A few hollow stalks
rise above the crown and end in many-petalled composite blooms.

**Frond (`frond`).** `Fern` calls the existing arching fern builder, whose
species builder `bracken` switches to bracken: creeping root-crown tubes,
fewer and larger fronds that uncurl upward and arch over, pinnae that shorten
toward the tip for a broad triangular outline, and a warm bronze tint.

**Succulent (`succulent`).** Bodies are `FormFlesh` tubes with a soft bulge
at every segment joint. Species builder `saguaro` grows a tall fluted column
on a woody collar, upturned arms built from an elbow plus a column, rings of
pale areole bristles and cream crown blooms on short stalks. Species builder
`aloe` grows a short crown with concentric whorls of thick tapering leaves
(outer whorls laid back, inner whorls upright) and tall spikes of tubular
orange blooms.

**Vine (`vine`).** `Climber` calls the existing twining climber builder.
`Vine` with species builder `grape_vine` grows a gnarled leaning trunk, one
to three horizontal woody cordons, upright shoots with broad leaves, a thin
helix tendril per shoot and hanging bunches of small round grapes built as
flesh spheres.

**Rhizome (`rhizome`).** Several knobbly runner tubes creep at the surface
from the origin. Spaced nodes alternate a pair of broad upright basal leaf
ribbons and an arching flower scape whose upper side carries a row of nodding
bell blooms. Runner axes use `AxisKind::Runner`, so runner-aware organs and
traits attach to them.

**Aquatic (`aquatic`).** `water_lily` grows a bottom crown under the
surface, flexible petioles that rise to round floating pads (ribbons cut to a
circle with a notch) and floating star blooms on short stalks. `cattail`
grows a stand of tall upright strap-leaf ribbons around slender stalks; each
stalk carries a cylindrical brown seed head as a fat flesh tube and a thin
bark spike above it.

**Colony (`colony`).** `moss_cushion` builds a low basal mat, a solid core
dome, a dense pack of tiny leafy spires and star-shaped shoot cards over the
dome. `lichen_patch` builds a low mat with flat wavy crust lobes radiating
outward, scale cards, upright cup stalks (podetia) and pale raised fruiting
discs (apothecia). Both use the `Scale` organ kind for their cards.

**Plant forms (`forms`).** The original bush, palm, shrub, ground and
flower builders stay unchanged for the existing library species, under the
same graph and mesh pipeline.

## Deterministic seed and variation

Every builder reads randomness only from the seeded `Rng` in
`src/tree/forms.rs` (a SplitMix-style stream from `params.seed`) and from
`keep_key(seed, index)` / `phase_of(seed, index, position)` hash helpers.
The tree engine uses its own seeded generator. LODs and wind phases use the
same stable keys, so a LOD never reshuffles leaves.

`Variation::apply_individual(&params, SeedMode::Random, index)` produces the
per-instance parameters for forests and ecosystems. `tests/morphology_engines.rs`
checks for every engine that the same seed gives the same mesh fingerprint,
a different seed gives a different mesh, and the same variation applied twice
gives the same mesh, different from the base.

## Tests and proof

- `tests/morphology_engines.rs` checks the registry, form ownership, graph
  validity, distinct geometry, LODs, growth stages, determinism, seed and
  variation response, graph JSON and species file round trips, glTF export
  and the smoke report for every engine.
- `tests/plant_architecture.rs` checks that the graph, organ library and
  species descriptor are shared across engines, including the branching
  tree, tuft and frond engines.
- `tests/library.rs` checks every library species (including the new engine
  species) for its own shape, materials, panel, season response, software
  thumbnail and glTF/OBJ export. `library::smoke_report()` is exported to the
  browser as `grove_species_library_smoke_test`.
- `grove_morphology_engines_smoke_test` in `src/web.rs` runs
  `morphology_smoke_report()` in the browser wasm build.

## How to add a new engine

1. **Pick the form.** If the new structure fits an existing form, add a
   species builder branch to that engine. If it needs a new plant form, add
   a `PlantForm` variant in `src/tree/model.rs` (update `ALL`, `label`, `id`,
   `parse`, the `hint` text and the UI panels), then add a `GraphEngine`
   variant in `src/tree/plant_graph.rs` (update `ALL`, `id`, `label`,
   `for_form`, `parse`, `form_name`), and map the form in
   `GraphEngine::for_form`.
2. **Write the builder.** Add `src/tree/forms/engines/<name>.rs` with a
   `pub(crate) fn build(params, rng, tubes, flesh, ribbons, cards, blooms,
   main_tubes)` function that fills the shared `FormStructure`. Keep the
   structure specific to the engine: build axes from tubes or flesh bodies,
   leaves from ribbons/cards, flowers from blooms, and roots from the form's
   root rule in `src/tree/roots.rs`. Never call the generic branching
   algorithm.
3. **Dispatch it.** Call the builder from `build_struct_with_relief` in
   `src/tree/forms.rs`. Extend `graph_from_structure` with the form's axis
   kind, ribbon/card organ kinds and bloom placement if the defaults do not
   fit, and add a `node_graph` summary arm.
4. **Register the engine.** Add a `MorphologyEngine` entry to the registry
   in `src/tree/morphology.rs` with its engine id, builder name, forms,
   structure sentence and sample species. Add the form key list to
   `generator_keys` and the phenology defaults in
   `src/tree/species_def.rs`.
5. **Add a species.** Add at least one library species in
   `src/tree/library.rs` (form, parameters, materials, palette, panel,
   group and builder name), and name it as the engine's `sample_species`.
6. **Prove it.** Run `cargo test --locked --test morphology_engines`,
   `--test library` and `--test plant_architecture`. Add the sample species
   to `tests/library.rs`, and add engine-specific assertions to
   `tests/morphology_engines.rs` when the structure has special rules.
7. **Document it.** Add the engine row to the table and a paragraph to this
   file.

## Related documents

- [`docs/PLANT_ARCHITECTURE.md`](PLANT_ARCHITECTURE.md): plant graph, organ
  library and species descriptor.
- [`docs/SPECIES.md`](SPECIES.md): species file format and library.
- [`docs/AUTHORING.md`](AUTHORING.md): connected plant-authoring workspaces.
