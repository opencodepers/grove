# Incremental growth updates

Age, maximum age, growth rate, stage, stage blend and site growth speed update
a built forest without regenerating a tree from the trunk when its generator
output would not change. A refresh of a 500-tree forest after changing a few
ages answers in well under the 100 ms budget; see `docs/PERFORMANCE.md` for the
measured numbers.

## What is an incremental update

The generator stores its output per tree: the built mesh for the current level,
plus the posed copy and cache. A growth edit does not always change that
output:

- **Age override** (`age_selected_trees`, `grove forest age`, MCP `age_trees`)
  sets the tree's age; the resolved stage and blend follow the age curve. Only
  the trees whose resolved stage or blend changes are regenerated from the
  generator. A tree whose new age lands in the same stage and blend keeps its
  exact mesh bytes.
- **Stage and stage blend** set directly on the forest: trees that keep the
  same resolved stage and blend keep their mesh.
- **Maximum age (lifespan) and growth rate**: stage resolution uses these
  values, so trees whose resolved stage or blend changes rebuild; trees whose
  resolved values stay the same keep their mesh.
- **Stage spread and age spread** are scatter values: changing them picks new
  per-tree values, so trees whose resolved stage or blend changes rebuild and
  unchanged trees keep theirs.
- **Site growth speed** (temperature, snow, terrain, crowding): this is the
  `growth_speed` multiplier per tree. When the stage is fixed, the mesh does
  not depend on it, so the readout updates with zero trees rebuilt. When a
  tree has an age override, the adaptive curve folds the site speed into the
  effective age; trees whose stage or blend then changes rebuild.

`ForestScene::refresh` compares the resolved stage, blend and age per tree
(and the environment and growth settings) instead of comparing the raw inputs.
The refresh note in the Forest panel says how many trees were rebuilt, for
example **Growth edit: rebuilt 3 of 500 trees in 3 tiles**.

## Where a full rebuild is needed

Use **Full rebuild** in the Forest panel (or change the setting back and forth)
when the change is not a pure function of the stored generator output:

- changing the variation preset, variation amount or variation seeds;
- changing the growth multiplier, LOD count or billboard settings;
- changing tree count, area size, density, spacing, cluster settings, tilt or
  species shares, which resample the scatter;
- sculpting or changing materials, which need new geometry or shading.

These changes are marked **hard reset** in the app and regenerate the whole
forest. The Forest panel note hover text says this, and the **Full rebuild**
button forces the same clean pass at any time.

## Readouts

Each tree carries `stage`, `stage_blend`, `age` and `growth_speed`. The Growth
window, Forest panel growth row and age scrub bar read those resolved values.
Exporters build from the current forest values, so exported stage, age and
growth speed match the viewport after an incremental update.

## Proof

- `tests/incremental_growth.rs`: growth values that keep stage and blend do
  not rebuild meshes; stage spread and site speed rebuild only trees whose
  stage changes; a 500-tree forest with three age changes refreshes in under
  100 ms and keeps the other 497 meshes byte-identical.
- `tests/incremental_growth.rs` also checks pure site-speed changes rebuild
  nothing when the stage is fixed.
- `tools/bench_incremental.rs` measures full build, incremental 3-tree age
  change, incremental all-tree age change and pure site speed; numbers are in
  `docs/PERFORMANCE.md`.
- Screenshots: `docs/shots/incremental-growth/` at 1440x900 and 1280x800,
  light and dark.
