# Growth stages

A growth stage gives a plant an age: **Seedling**, **Sapling**, **Young**,
**Mature** or **Old**. The stage does not scale a finished mesh. It changes the
real generator inputs: trunk height and girth, branch levels, split angles,
taper, branch count and length, crown spread, leaf card size and count, and
the root flare at the base of the trunk.

**Mature is the unchanged reference.** A plant with the default stage builds
exactly as it did before growth stages existed, so old scenes, species,
presets and forests do not move.

## The five looks

| Stage | Trunk height | Trunk girth | Branch count | Branch length | Leaf size | Crown spread | Leaf density | Levels | Split angle | Trunk taper | Crown taper | Root flare |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Seedling | 14% | 24% | 15% | 50% | 135% | 52% | 55% | -3 | 72% | 120% | 60% | 20% |
| Sapling | 34% | 44% | 35% | 56% | 122% | 70% | 78% | -2 | 84% | 110% | 80% | 50% |
| Young | 64% | 72% | 68% | 84% | 110% | 88% | 94% | -1 | 94% | 104% | 92% | 80% |
| Mature | 100% | 100% | 100% | 100% | 100% | 100% | 100% | 0 | 100% | 100% | 100% | 100% |
| Old | 118% | 145% | 58% | 132% | 130% | 114% | 42% | -1 | 108% | 86% | 112% | 200% |

The percentage is multiplied into the base plant setting:

- **Trunk height and girth** scale `trunk_height` and `base_radius`.
- **Branch count** scales `branch_count`, `children_per_split` and per-level
  counts. Zero stays zero and a positive count stays at least one.
- **Branch length** scales `length_ratio` and per-level lengths, so children
  stay a fraction of their parent and are clamped inside the generator range.
- **Leaf size** scales `leaf_size` for both card and real leaf meshes.
- **Leaf density** multiplies `leaf_density` (the leaf count on branches)
  after any season density is applied. A low density writes fewer leaf
  triangles; it is not a transparent material.
- **Crown spread** scales `spread`.
- **Levels** adds to `levels`, keeping at least one level when the base plant
  has branches. A pine with one level keeps one level at every stage.
- **Split angle** scales `split_angle` and per-level angles.
- **Trunk taper** scales `taper`; **crown taper** scales `crown_taper` and
  per-level taper.
- **Root flare** scales the `root_flare` multiplier. The generator's flare at
  the ground is `1 + (0.12 - t) / 0.12 * 0.65 * root_flare` for `t < 0.12`, so
  Mature keeps the classic flare and Old grows a wider, thicker base. Seedling
  and Sapling carry less.

Old therefore has a thicker, taller trunk with a stronger root flare, fewer
but longer and larger branches, fewer branch levels and sparse foliage made of
larger leaves. Seedling is a small, simple, low-branch plant with a thin flare
and a compact crown. The generator settings themselves change; the stage is
not a single scalar multiply on the finished mesh. Zones mirror the same
values so any later zone sync agrees with what the generator built.

## Blend amount

The **Blend** slider runs from 0 to 1. `0` is the chosen stage and `1` is the
next older stage; values in between mix every stage scale, angle, taper and
level offset. Endpoints are exact: `stage_params(p, stage, 0)` is the stage's
full look and `stage_params(p, stage, 1)` equals the next stage at blend 0.
Old is the last stage, so its blend stays Old at every amount. A non-finite
blend behaves like 0.

| Chosen stage | 0 is | 1 is |
| --- | --- | --- |
| Seedling | Seedling | Sapling |
| Sapling | Sapling | Young |
| Young | Young | Mature |
| Mature | Mature | Old |
| Old | Old | Old |

## Forest stage spread

A forest can hold trees of different ages. **Stage spread** runs from 0 to 1:

- `0` keeps every tree at the forest stage, blend and shape. Nothing moves.
- Values above 0 move each tree along the age range by a deterministic hash of
  the forest seed and the tree index. `1` lets a tree land anywhere from
  Seedling to Old, whatever the base stage.
- The same seed, stage, blend and spread give the same stages and the same
  meshes every time. Another seed gives another mix.
- A base stage of Old spreads to younger trees; a base stage of Seedling
  spreads to older ones; Mature spreads both ways.

Per-tree stage overrides in the species list are the starting point for that
species before the forest spread is applied. A spread of 0 keeps an entry's
stage and blend exactly.

## In the app

- **Generation panel, Growth row.** Five stage buttons, Seedling, Sapling,
  Young, Mature and Old, select the stage; the selected stage uses the accent
  state. Hovering a stage describes its full set of scales. The **Blend**
  slider sets the blend to the next older stage and prints the value. The
  **Growth window** button opens the five-stage window. In **Forest** mode a
  third line adds the **Stage spread** slider; the row sits below the Season
  row at the top of the Generation panel.
- **Growth window.** The same species is shown at Seedling, Sapling, Young,
  Mature and Old side by side. Every picture comes from the real wgpu viewport
  pipeline, built from the current tree parameters, materials, season and
  animation growth with one shared camera frame, so the height, girth, branch,
  leaf and flare changes show side by side. The selected stage has a highlight;
  clicking a preview selects that stage. The previews refresh when the tree,
  materials, season or animation growth change.
- **Season window.** The four season previews use the current growth stage, so
  changing stage while the Season window is open updates that window too.
- **Forest mode.** The forest's stage and blend apply to every tree; a species
  entry can override them for its own trees. Stage spread mixes ages by the
  forest seed. Exported forest models and `forest.json` use the same resolved
  per-tree stages.
- **Saving.** Scene, species and preset files save the stage, blend and forest
  spread. Opening or loading a file applies the stage once, not twice. A
  species loaded into the app brings its stage and blend.

## In files

Species files, scene files, forest files and presets carry `stage` and
`stage_blend`; scenes, forest files and forest presets also carry
`stage_spread`:

```json
"stage": "Young",
"stage_blend": 0.4,
"stage_spread": 0.75
```

- `GrowthStage` serializes as `Seedling`, `Sapling`, `Young`, `Mature` or
  `Old`. Lowercase names are accepted when reading. The command line and
  `forest.json` use the lowercase ids `seedling`, `sapling`, `young`, `mature`,
  `old`.
- A forest file, forest preset and scene forest block hold the forest's
  `stage`, `stage_blend` and `stage_spread`. Each species entry may carry its
  own `stage` and `stage_blend`.
- A species file and a plant preset embed the species `stage` and
  `stage_blend`.
- A forest export writes `stage`, `stage_blend` and `stage_spread` at the top
  of `forest.json` and each tree's resolved `stage` and `stage_blend` on its
  entry.
- Missing stage fields load as Mature, blend 0 and spread 0, so old files keep
  their original output. A `root_flare` of 1 is the default and is not written
  into older or staged species files.

## Command line and MCP

`grove new`, `grove export`, `grove atlas` and `grove render` accept:

| Flag | Meaning |
| --- | --- |
| `--stage seedling\|sapling\|young\|mature\|old` | The growth stage to apply. |
| `--stage-blend 0..1` | Blend from the chosen stage (0) to the next older stage (1); default 0. |
| `--stage-spread 0..1` | Forest stage spread. `--stage-spread` also turns on Forest mode unless `--forest false` is given. |

```sh
grove new --preset oak --stage young --stage-blend 0.4 --out oak_young.json
grove render oak_young.json --stage mature --stage-blend 0.4 --out oak.png
grove export oak_young.json --format glb --stage old --out old_oak.glb
grove new --preset oak --stage mature --stage-spread 0.8 --forest --out mixed.json
```

With a forest file, no stage flags keep the forest's own stage, blend and
spread. A bad stage name fails with `Cannot read --stage '...'. Use seedling,
sapling, young, mature or old.`; a blend or spread outside 0 to 1 fails with a
line about `--stage-blend` or `--stage-spread`.

MCP tools take `stage`, `stage_blend` (or `stageBlend`) and `stage_spread`
(or `stageSpread`) on `new_tree`, `export`, `atlas` and `render_preview`.

## Render and export

The same staged plant reaches every output:

- **Viewport.** The wgpu viewport builds the staged parameters through
  `stage_params` before generation.
- **Software preview.** `grove render` and headless tests use the scene's
  effective parameters, with the season and stage applied.
- **glTF/GLB and OBJ.** Single-tree exports write the staged geometry; forest
  exports build every tree at its resolved stage, including stage spread.
- **Billboards, LODs, atlases and collision proxies.** All are built from the
  staged tree. Forest billboards use each species' base stage.
- **Browser build.** Shares the viewport, generator and exporters, so a saved
  stage and forest spread show in the browser build too. The five-preview
  Growth window is desktop-only, like the Season window; the browser shows the
  selected stage in the viewport and a note in the window.

## GPU wind on the single tree

The single-tree viewport uses the same instanced GPU wind path as the forest.
The tree is uploaded once with an identity transform, neutral shape variation
and the plant seed as its wind place; each frame writes only the wind uniform
and the clock, so the mesh is not re-posed on the CPU or re-uploaded. The CPU
pose in `src/wind.rs` stays the reference, and `src/wind_shader.rs` keeps the
shared engine copy. `tests/wind_channels.rs` reads the instanced shader's world
positions back from the GPU for bark, roots and leaves at three wind moments
and holds every vertex to `wind::apply_place` within 0.1 mm.

The instanced forest viewport now also keeps per-tree shape variation in its
instance data: height and width scale, a slow twist about Y, a lean of the top
and a lump that changes the branch spread, all derived from the tree seed
offset and index. One shared mesh per species and LOD still costs one draw call
per material part, and `tests/wind_channels.rs` checks that two trees in one
group have different shapes while the single tree stays exact to the CPU pose.

## Growth animation bake (glTF)

Export a seedling-to-final clip next to the static mesh and the wind clip:

- App: Output panel **Growth bake (glTF)** checkbox and seconds field (0.5 to
  10, default 3.0), under the **Wind bake (glTF)** row. Both can be on at once.
- CLI: `grove export tree.json --format glb --out oak.glb --growth-bake on --growth-seconds 3`
  (default 3.0 s, 30 keys per second, clamped to 0.5 to 10 s).
- MCP: `export` tool arguments `growth_bake` (bool or on/off), `growth_seconds`,
  plus `wind_bake`, `wind_seconds`, `wind_fps`.

The bake writes a `growth` animation with one scale channel per skeleton joint
(no rotation or translation channels). Each bone grows from 0.4% to full size
with an ease-out curve between its birth time and the clip end. Birth order
follows the branch order: the trunk bone starts first (about 5% into the clip),
deeper branch orders start later, bones that carry leaves open after their own
branch, and the tree seed shifts each bone by up to 0.10 of the clip so two
seeds grow on different timings. The last key is always exactly 1.0 on every
bone. When wind and growth are both on, the GLB has one skin, one joint set,
a `wind` clip with rotation channels and a `growth` clip with scale channels.
Forest exports reject the bake, and so do OBJ exports; the bake is for the
single tree glTF row. The browser build downloads the same baked GLB.

## Proof and pictures

- `tests/growth.rs` checks the stage looks and blend endpoints, Mature
  equality with the old generator output, real generator changes, root flare,
  round-trips in species, scene, presets, forest files and `forest.json`,
  deterministic stage spread, per-species overrides, CLI and MCP flags,
  headless renders for all five stages, `gpu::render_stages`, the Growth
  window previews and the app save/reopen state.
- `docs/shots/growth/` holds the 1440x900 and 1280x800 app screenshots with the
  Growth window open, a forest view with the Stage spread slider, the
  five-stage comparison strip drawn by the real GPU renderer, and `scene.json`.
- `tests/growth_bake.rs` checks the off-by-default static export (byte equal),
  the growth clip (seedling start, full-size end, monotonic bones, trunk before
  deepest branches, leaf-bearing bones after bare ones), seed timing, clamping,
  GLB scale channels, wind and growth beside each other on one skin, the CLI
  flags and errors, and the MCP arguments and export tool schema.
- `tests/wind_channels.rs` holds the instanced GPU single-tree pose to the CPU
  pose within 0.1 mm and checks the per-tree instance shape variation.
- `docs/shots/growth-bake/` holds the 1440x900 and 1280x800 app screenshots
  with the single tree bent by GPU wind and the Output panel scrolled to the
  Wind bake and Growth bake rows, plus `scene.json`. Both images were opened
  and checked.
