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

## Every former full-rebuild case

`ForestScene::refresh` now handles the cases that used to force a full rebuild:

| Change | What happens |
| --- | --- |
| **Layout** (count, area, density, spacing, cluster, tilt, species shares) | Every tree moves or changes, so the refresh plans the change, sees it is wholesale and runs one full pass. Status: **Full pass (wholesale change)**. |
| **Variation** (variation preset, amount, seeds, mutation) | Every tree's generated shape can change; one full pass, same result as a fresh build. |
| **Growth multiplier** | Every tree is built again at the new growth; one full pass. |
| **Sculpt** (dabs added or changed on a species) | Changed species rebuild; when every species' shape changes, one full pass. |
| **Material** (bark, leaf, snow colours, texture, shader graph) | No mesh is regenerated: every tree keeps its stored generator output and only its materials update. |
| **Season** (season or season amount) | Seasonal growth inputs change the shape of every tree of the season, so the change is wholesale: one full pass, and the stored season and look update. |
| **LOD cap** | The refresh asks the camera for the level each tree should show. Trees that keep their level reuse their stored mesh; trees whose level the new cap changes rebuild. |
| **Billboard switch** | Trees already far enough for a billboard, or that now cross the distance, rebuild; near trees at the same level and other species reuse their stored meshes. |
| **Age, stage, blend, spread, site growth speed, environment, obstacles, ecosystem fields** | The existing per-tree refresh reuses meshes whose resolved stage, blend, age and environment results stay the same. |

### Wholesale fallback

Before planning reuse, the refresh checks cheaply for a wholesale change: a
new growth multiplier, a new variation, a layout where fewer than 35 percent
of the old trees keep their place, or a species shape change for every
species. These run the same code path as a fresh full build, so the
incremental path pays no reuse bookkeeping and is not slower than a full
rebuild.

When a reuse plan would rebuild 65 percent or more of the trees, the plan is
dropped and one full pass runs instead. It reports `full_pass: true`, and the
status bar says **Full pass (wholesale change): rebuilt all N trees in M tiles
in T ms**. Otherwise the status bar names the edit, for example **Material:
rebuilt 0 of 500 trees in 0 tiles**. During a live slider drag it says **Live
preview**, and release says **Settled rebuild**. The Forest panel still has a
**Full rebuild** button for a clean pass at any time.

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
- `tests/incremental_cases.rs`: a 500-tree forest with layout, variation,
  growth multiplier, sculpt, LOD cap, billboard, material and season changes.
  Layout, variation, growth multiplier and sculpt run one full pass and report
  it; material rebuilds zero trees; LOD and billboard reuse the unchanged
  species and near trees; season runs one full pass. Each case is compared
  with a fresh full build for identical trees and mesh bytes, and fails if the
  incremental path is slower than the full rebuild by more than 20 percent
  (median of five alternating runs, including the release of the old trees).
- `tools/bench_incremental.rs` measures full build, incremental 3-tree age
  change, incremental all-tree age change and pure site speed; numbers are in
  `docs/PERFORMANCE.md`.
- Screenshots: `docs/shots/incremental-growth/` at 1440x900 and 1280x800,
  light and dark.
