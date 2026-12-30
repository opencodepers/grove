# Growth stages and age

A plant has a real age in years, from birth (0) to its lifespan (max age),
and an age gives it a growth stage: **Seedling**, **Sapling**, **Young**,
**Mature** or **Old**. The stage does not scale a finished mesh. It changes
the real generator inputs: trunk height and girth, branch levels, split
angles, taper, branch count and length, crown spread, leaf card size and
count, and the root flare at the base of the trunk.

**Mature is the unchanged reference.** A plant with the default stage and no
age builds exactly as it did before growth stages existed, so old scenes,
species, presets and forests do not move.

## Age in years

Every species has a **lifespan** (max age) and a **growth rate**:

- **Max age** is the lifespan in years: the age at which the plant reaches
  Old. Default 400, range 1 to 5000. `--max-age` and MCP `max_age` set it;
  files call it `lifespan`.
- **Growth rate** bends how much of the life is spent at each age. Default 1,
  range 0.05 to 10. A rate above 1 reaches every stage earlier in life, a
  rate below 1 later. `--growth-rate` and MCP `growth_rate` set it.

The age becomes a fraction of the lifespan, `f = age / lifespan`. The growth
rate bends that fraction into a life progress from 0 to 1:

```
progress = 1 - (1 - f)^rate
```

The progress lies inside one of five stage bands (`STAGE_STARTS` =
`0, 0.06, 0.16, 0.38, 0.65`) and the blend from that stage to the next eases
out inside the band (`1 - (1 - u)^2`). Growth is fast when young and slow when
old: each band takes more years than the one before it, and within a band the
change is fast at the start and slow at the end.

| Stage | Progress band | Age band at the defaults (max age 400, rate 1) |
| --- | --- | --- |
| Seedling | 0.000 to 0.060 | 0 to 24 years |
| Sapling | 0.060 to 0.160 | 24 to 64 years |
| Young | 0.160 to 0.380 | 64 to 152 years |
| Mature | 0.380 to 0.650 | 152 to 260 years |
| Old | 0.650 to 1.000 | 260 to 400 years |

- `age 0` is Seedling at blend 0 and the lifespan is Old.
- `age_to_stage(age, lifespan, rate)` returns the stage and blend for an age;
  `stage_to_age(stage, blend, lifespan, rate)` is its inverse.
- `stage_age_range(stage, lifespan, rate)` returns the `[start, end]` years of
  one stage, and `progress_to_age` / `age_progress` convert between years and
  progress.
- When an age is set, the age drives the stage and blend. When no age is set
  (an old file without `age`), the stored stage and blend are used exactly as
  before. Selecting a stage button or moving the Blend slider writes the age
  of that stage and blend, so the two views agree.

### Age controls in the app

- **Generation panel, Growth row.** The **Age** field takes a typed age in
  years (for example `150`) and the slider next to it moves from 0 to max age
  with 0.5-year steps; both set the age at once and the tree moves smoothly
  through every stage. The caption below reads
  `<Stage> · ages A–B yr · max M yr`, so the stage name and its age range are
  always visible. **Max age** and **Rate** set the lifespan and growth rate;
  changing max age clamps the age and any age spread.
- **Growth window.** Five stage previews sit side by side as before, and an
  **age strip** under them shows the same species at ages from 0 to max age
  with the real renderer. Clicking an age preview sets that age. The selected
  age and its stage show under each preview.
- **Viewport growth scrub bar.** A bar overlays the bottom centre of the
  viewport: a **track in years** from birth to the lifespan with a tick at
  every stage start, the label **Age**, and the readout `N yr · Stage`. Drag
  or click the track to scrub the age; the tree follows the age curve.
  `state.set_age` is the one path, so the scrub bar, the Age field, the
  slider, the Growth window and the stage buttons all agree.
- **Output panel, Growth bake (glTF).** A **yr/s** field sets the pace of the
  growth clip (0 spreads the whole life over the clip) and the readout shows
  `Year 0 → N yr`, the last age the clip reaches.
- **Forest mode.** See **Forest age spread** and **Adaptive growth** below.
- **Browser build.** Shares the Growth row, Age field and slider, Growth
  window, scrub bar and exporters. The Growth window draws the five stage
  previews and the age strip with the software preview (same framing, colours
  and caching key as the desktop strips), so it works in the browser too. The
  Season window previews remain desktop only.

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

## Forest age spread

A forest can hold trees of different ages. Turn on **Age spread** in the
Growth row of the Generation panel and set **Youngest age** and **Oldest age**
in years:

- Each tree gets an age from the forest seed and its tree index:
  `age = low + (high - low) * hash_unit(seed, index)`, clamped to the range
  and to 0 through max age. A stand has saplings next to old trees.
- The same seed, range and index always give the same age; another seed gives
  another mix. The order of trees in the forest does not matter.
- Age spread wins over a single forest age, and a single forest age wins over
  the old **Stage spread** slider. Setting an age clears Age spread; turning
  Age spread off leaves the forest's stage and blend in charge.
- The resolved per-tree age drives the tree's stage and blend through the age
  curve (and the site growth speed below). Species entries with their own
  `age` use that age when Age spread is off.

### Forest stage spread

Without an age or Age spread, **Stage spread** still works from 0 to 1:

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

## Adaptive growth by site

The environment and the neighbours scale how fast a tree grows for its age,
so two trees of the same age on different ground look different. A **site
growth speed** multiplies the age before the stage is chosen:
`adaptive_age_to_stage(age, lifespan, rate, speed)` is
`age_to_stage(age * speed.clamp(0.05, 1.0), lifespan, rate)`. The age itself
is not changed; only the progress along the age curve.

`site_growth_speed(&SiteClimate)` multiplies seven factors and clamps the
product to 0.10 through 1.0. A flat, sunny, open site at 15 °C on soil with
best moisture and no crowding is speed 1.0:

| Factor | Speed factor | Notes |
| --- | --- | --- |
| Slope | `1 - 0.55 * (slope / slope_limit)^2`, at least 0.15 | At the slope limit growth is about half. A slope limit of 0 or less turns the test off (factor 1). |
| Sun | `0.65 + 0.35 * sun` | `sun` is 1 on flat ground in full sun and falls on a slope that faces away, from the environment's light strength and sun direction. Light off gives `sun = 1`. |
| Shade | `1 - 0.45 * shade` | `shade` runs 0 to 1 from larger neighbours. |
| Moisture | `1 - 0.45 * min(abs(m - 0.6) / 0.6, 1)` | 0.6 is the best moisture; dry soil slows more than wet soil. No ecosystem gives 0.6. |
| Crowding | `1 - 0.40 * crowding` | `crowding` runs 0 to 1 from neighbours within reach. |
| Temperature | `1 - 0.015 * (T - 15)` above 15 °C, `1 - 0.024 * (15 - T)` below, floors 0.55 and 0.25 | Air temperature in °C, 15 °C is best (factor 1). Cold slows faster than heat: 0 °C is about two thirds, -10 °C is 40%, 30 °C is about three quarters, 40 °C is five eighths. |
| Soil | Soil 1.0, Sand 0.72, Rock 0.55, Snow 0.45 | The ground type at the place: the Environment Surface setting, or, on hills, rock on steep ground, snow above the snow line and sand below the sand level. |

- **Single tree.** With the Environment section on, the slope, sun exposure,
  air temperature (`environment.temperature`) and the soil type at the
  plant's place (`params.place` and `params.seed`) feed the speed; there are
  no neighbours. With the environment off the speed is 1.
  `SceneFile::effective_stage()`, `SpeciesFile::effective_stage()` and the
  app all use the same rule. The Environment section has a **Temperature**
  field from -30 to 45 °C (default 15) beside the Surface buttons; the CLI
  flag is `--env-temperature` and the MCP argument is `env_temperature`.
- **Forest.** Each tree reads the terrain slope, sun exposure, soil type and
  air temperature of its own position from its species' environment (the
  forest environment when the forest Environment is on, or a species' own
  Environment). Neighbours
  within `(spacing * 3).clamp(5, 12)` metres shade and crowd it. Each
  neighbour adds `falloff = 1 - distance / radius` to crowding, and crowding
  is the sum divided by 5, clamped to 0 to 1. A neighbour larger than this
  tree (`other.scale > own.scale * 1.02`) also adds shade:
  `falloff * clamp(other.scale / own.scale - 1, 0, 1).max(0.25)`, clamped to
  0 to 1. Ground moisture comes from the Ecosystem layer when it is on;
  otherwise moisture is 0.6.
- **Neutral forests.** When no environment and no ecosystem is on (and no
  species has its own environment on), every forest speed is 1.0, so old
  forests build the same as before. Only trees with an age or Age spread use
  the speed; stage-spread trees keep their old look.
- Each built tree carries its `growth_speed`. `forest.json` writes it on the
  tree entry only when it differs from 1 by more than 0.001.

## In the app

- **Generation panel, Growth row.** Five stage buttons, Seedling, Sapling,
  Young, Mature and Old, select the stage; the selected stage uses the accent
  state. Hovering a stage describes its full set of scales. The **Blend**
  slider sets the blend to the next older stage and prints the value. The
  **Growth window** button opens the five-stage window. The **Age** field and
  slider, the stage and age range caption, **Max age** and **Rate** sit in the
  same row. In **Forest** mode the **Age spread** checkbox sits on its own
  line; when it is on, the **Ages** line under it holds the **Youngest age**
  and **Oldest age** fields with year suffixes, wide enough to read in full
  at 1280×800, and below it the **Stage spread** slider. The row sits below the Season row at the top of the
  Generation panel.
- **Growth window.** The same species is shown at Seedling, Sapling, Young,
  Mature and Old side by side, with the age strip from 0 to max age under
  them. Every picture comes from the real wgpu viewport pipeline, built from
  the current tree parameters, materials, season and animation growth with
  one shared camera frame, so the height, girth, branch, leaf and flare
  changes show side by side. The selected stage has a highlight; clicking a
  stage selects it and clicking an age preview sets that age. In the browser
  build, where there is no offscreen GPU path, the same five stage previews
  and age strip are drawn with the software preview again, so the window
  works there too.
- **Viewport scratch bar.** The Age scrub bar at the bottom centre of the
  viewport scrubs the age directly; the breadcrumb readout shows the year and
  the stage.
- **Season window.** The four season previews use the current growth stage, so
  changing stage or age while the Season window is open updates that window
  too.
- **Forest mode.** The forest's age, lifespan, growth rate, Age spread, stage
  and blend apply to every tree; a species entry can override them for its
  own trees. Adaptive growth reads the forest's or species' environment, the
  Ecosystem layer and the neighbours. Exported forest models and `forest.json`
  use the same resolved per-tree ages, stages and growth speeds.
- **Output panel.** The glTF growth bake row takes the clip seconds, the pace
  in years per second (`yr/s`) and shows the year readout.
- **Saving.** Scene, species and preset files save age, lifespan, growth rate,
  stage, blend and forest spread. Opening or loading a file applies the stage
  once, not twice. A species loaded into the app brings its age, lifespan,
  growth rate, stage and blend.

## In files

Species files, scene files, forest files and presets carry `stage`,
`stage_blend`, `age`, `lifespan` and `growth_rate`; scenes, forest files and
forest presets also carry `stage_spread` and `age_spread`:

```json
"stage": "Young",
"stage_blend": 0.4,
"stage_spread": 0.75,
"age": 150.0,
"lifespan": 400.0,
"growth_rate": 1.0,
"age_spread": [20.0, 350.0]
```

- `GrowthStage` serializes as `Seedling`, `Sapling`, `Young`, `Mature` or
  `Old`. Lowercase names are accepted when reading. The command line and
  `forest.json` use the lowercase ids `seedling`, `sapling`, `young`, `mature`,
  `old`.
- `age` is optional and is not written when missing. `lifespan` defaults to
  400 and `growth_rate` to 1. `age_spread` is `[youngest, oldest]` and is not
  written when off.
- A forest file, forest preset and scene forest block hold the forest's
  `stage`, `stage_blend`, `stage_spread`, `age`, `lifespan`, `growth_rate` and
  `age_spread`. Each species entry may carry its own `age`, `lifespan`,
  `growth_rate`, `stage` and `stage_blend`.
- A species file and a plant preset embed the species `age`, `lifespan`,
  `growth_rate`, `stage` and `stage_blend`.
- A forest export writes `lifespan`, `growth_rate`, `age` and `age_spread`
  (when set) at the top of `forest.json`, and each tree's resolved `age`,
  `stage`, `stage_blend` and `growth_speed` (when not 1) on its entry. Every
  tree with an age also carries it in its GLB node name, for example
  `tree_0001_oak_age150`, and in its OBJ group and `forest.json` name.
- Missing stage and age fields load as Mature, blend 0, spread 0 and no age,
  so old files keep their original output. A `root_flare` of 1 is the default
  and is not written into older or staged species files.

## Command line and MCP

`grove new`, `grove export`, `grove atlas` and `grove render` accept:

| Flag | Meaning |
| --- | --- |
| `--stage seedling\|sapling\|young\|mature\|old` | The growth stage to apply. |
| `--stage-blend 0..1` | Blend from the chosen stage (0) to the next older stage (1); default 0. |
| `--stage-spread 0..1` | Forest stage spread. `--stage-spread` also turns on Forest mode unless `--forest false` is given. |
| `--age YEARS` | Age in years, 0 to 5000; clamped to the lifespan. Drives the stage and blend along the age curve. |
| `--max-age YEARS` | Lifespan in years, 1 to 5000; default 400. |
| `--growth-rate RATE` | Growth rate from 0.05 to 10; default 1. |
| `--age-spread MIN,MAX` | Forest Age spread in years. Each tree gets an age from the forest seed inside the range. Turns Forest mode on unless `--forest false` is given. |
| `--growth-years-per-second N` | glTF growth bake pace in years per second, 0.05 to 5000. Omit to spread the whole life over the clip. |

```sh
grove new --preset oak --age 150 --max-age 400 --out oak_150.json
grove render oak_150.json --age 150 --out oak_150.png
grove export oak_150.json --format glb --age 320 --out oak_320.glb
grove new --preset oak --age-spread 20,350 --forest --out mixed_forest.json
grove export oak_150.json --format glb --growth-bake on --growth-seconds 5 --growth-years-per-second 80 --out oak_grow.glb
```

With a forest file, no age or stage flags keep the forest's own age, stage,
blend, spread and lifespan. A bad stage name fails with `Cannot read --stage
'...'. Use seedling, sapling, young, mature or old.`; a blend or spread
outside 0 to 1, an age outside 0 to 5000, a lifespan outside 1 to 5000, a
growth rate outside 0.05 to 10, a bad `--age-spread` pair or a bad pace each
fail with a line that names the flag and its range.

MCP tools take `age`, `max_age` (or `maxAge`), `growth_rate` (or
`growthRate`) and `age_spread` (or `ageSpread`, as `[min, max]` or `"min,max"`)
on `new_tree`, `export` and `render_preview`. The `export` tool also takes
`growth_years_per_second` (or `growthYearsPerSecond`).

## Render and export

The same aged plant reaches every output:

- **Viewport.** The wgpu viewport builds the staged parameters through
  `stage_params` before generation, with the stage and blend from the age and
  site speed.
- **Software preview.** `grove render` and headless tests use the scene's
  effective parameters, with the season and stage applied.
- **glTF/GLB and OBJ.** Single-tree exports write the staged geometry; forest
  exports build every tree at its resolved age, stage, blend and growth speed,
  and name nodes with the age.
- **Billboards, LODs, atlases and collision proxies.** All are built from the
  staged tree. Forest billboards use each species' base stage.
- **Browser build.** Shares the viewport, generator and exporters, so a saved
  age, age spread and forest spread show in the browser build too. The Growth
  window previews are desktop-only, like the Season window; the browser shows
  the selected age, stage and age range and the viewport scrub bar.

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

Export a birth-to-final clip next to the static mesh and the wind clip:

- App: Output panel **Growth bake (glTF)** checkbox, seconds field (0.5 to 10,
  default 3.0) and **yr/s** field (0 spreads the whole life over the clip
  length, 0.05 to 5000 years per second), under the **Wind bake (glTF)** row.
  The readout shows `Year 0 → N yr`, the last year the clip reaches (capped at
  the plant's age when it has one, else the lifespan). Both bakes can be on at
  once.
- CLI: `grove export tree.json --format glb --out oak.glb --growth-bake on --growth-seconds 3`
  (default 3.0 s, 30 keys per second, clamped to 0.5 to 10 s), plus
  `--growth-years-per-second N` to set the pace.
- MCP: `export` tool arguments `growth_bake` (bool or on/off), `growth_seconds`,
  `growth_years_per_second`, plus `wind_bake`, `wind_seconds`, `wind_fps`.

The bake writes a `growth` animation with one scale channel per skeleton joint
(no rotation or translation channels). Clip time maps to age in years: the
clip starts at birth (0 years) and ends at the end age, which is the plant's
age when the scene sets one and the lifespan otherwise. With no pace the clip
spans birth to the end age, so each key has age `end_age * t / seconds`; with
a pace of N years per second the age at time `t` is `N * t`, clamped to the
end age. Each bone
grows from 0.4% to full size along the age curve: the key's progress is the
same `1 - (1 - age/lifespan)^rate` as the stage look, so growth is fast when
young and slow when old. Birth order follows the branch order: the trunk bone
starts first, deeper branch orders start later, bones that carry leaves open
after their own branch, and the tree seed shifts each bone by up to 0.10 of
the clip so two seeds grow on different timings. The last key is always
exactly 1.0 on every bone. The growth animation carries
`extras.grove.growth = { lifespan, growth_rate, start_year, end_year, years_per_second, years: [start, end] }`.
When wind and growth are both on, the GLB has one skin, one joint set, a
`wind` clip with rotation channels and a `growth` clip with scale channels.
A forest glTF export bakes growth too: every tree node gets its own joint set
and skin under the node, and one `growth` clip carries the scale channels of
every tree, each along its own age (from Age spread or the stand age) and seed.
`extras.grove.growth.trees` lists each tree's `lifespan`, `growth_rate`,
`start_year`, `end_year` and `years_per_second`; the shared-mesh route writes
the mesh once and still grows tree by tree. OBJ exports drop both bakes with a
reason in the export log, and wind bake stays on the single tree glTF row (a
forest wind bake is dropped with its reason in the app and browser export log;
the CLI rejects it). The root node and the wind clip carry
`extras.grove.wind = { seconds, fps, keys, bones, loop }`, and the root carries
`extras.grove.growth = { seconds, lifespan, growth_rate, start_year, end_year,
years_per_second, years }` beside the clip-level growth block; a forest root
carries `extras.grove.growth` too. The browser build runs the same bake code
and Output panel rows and downloads the same baked GLB (`wind` and `growth`
clips plus the `extras.grove` blocks); a bake that cannot run is dropped with
`drop wind bake: ...` / `drop growth bake: ...` in the export log, the same way
shader drops are reported.

## Proof and pictures

- `tests/growth.rs` checks the age curve (age drives the stage and blend
  through every band, fast early and slow late), stage looks and blend
  endpoints, Mature equality with the old generator output, real generator
  changes, root flare, round-trips of age, lifespan and growth rate in species,
  scene, presets, forest files and `forest.json`, deterministic forest Age
  spread and stage spread, per-species overrides, CLI and MCP flags, headless
  renders for all five stages, `gpu::render_stages`, the Growth window
  previews and age strip, and the app save/reopen state.
- `tests/adaptive_growth.rs` checks each site factor (including air
  temperature and soil type on a single tree and in a forest) and the neutral speed,
  the clamp and non-finite fallbacks, `adaptive_age_to_stage` matching the
  age curve at the scaled age, a single tree on a hill growing slower on a
  steep dark place than on a flat sunlit one (different stage and mesh at the
  same age), neutral single trees with the environment off, forest speeds in
  range with a spread and deterministic per seed, stages and blends following
  each tree's speed, different meshes for same-age trees, neutral forests with
  the environment and ecosystem off (no `growth_speed` written), `growth_speed`
  in `forest.json` only where it differs from 1, ecosystem moisture and
  crowding changing speeds, a dense stand averaging slower than a sparse one,
  and Age spread with the environment together.
- `tests/growth_bake.rs` checks the off-by-default static export (byte equal),
  the growth clip following the age curve (key progress matches the age curve
  at the key's year), whole-life and fixed years-per-second pacing, the year
  readout in the GLB extras, seedling start, full-size end, monotonic bones,
  trunk before deepest branches, leaf-bearing bones after bare ones, seed
  timing, clamping, GLB scale channels, wind and growth beside each other on
  one skin, the CLI flags and errors, and the MCP arguments and export tool
  schema. For forests it checks the bake on three trees in both the per-tree
  and shared-mesh routes: one `growth` clip, one skin and joint set per tree
  with skin joints equal to joints, seedling start and full-size end, per-tree
  `extras.grove.growth.trees` end years equal to each tree's age, wind bake
  rejected for forests, and the static export unchanged when the bake is off.
- `tests/wind_channels.rs` holds the instanced GPU single-tree pose to the CPU
  pose within 0.1 mm and checks the per-tree instance shape variation.
- `tests/shell.rs` checks the viewport Age scrub bar drags and clicks the age
  and reports `Age scrub`.
- `docs/shots/growth/` holds the 1440x900 and 1280x800 app screenshots with the
  Growth window open, a forest view with the Stage spread slider, the
  five-stage comparison strip drawn by the real GPU renderer, and `scene.json`.
- `docs/shots/growth-bake/` holds the 1440x900 and 1280x800 app screenshots
  with the single tree bent by GPU wind and the Output panel scrolled to the
  Wind bake and Growth bake rows, plus `scene.json`.
- `tests/browser_wind_bake.rs` (2 tests) checks the browser export path
  downloads a GLB with the `wind` and `growth` clips, their channel counts and
  the root and clip `extras.grove.wind` / `extras.grove.growth` blocks, and
  that a bake that cannot run (wind on a forest, either bake on OBJ) is dropped
  with its reason. `tests/browser_wind_bake_smoke.mjs` drives the built wasm
  app in Chromium: both Output rows on, glTF export clicked and the downloaded
  GLB read back (single tree: 181 bones, `wind` 181 rotation channels, `growth`
  181 scale channels; 20-tree forest: `growth` 3620 channels over 20 trees;
  forest wind and OBJ bakes log their drop reasons).
- `docs/shots/browser-wind-bake/` holds the 1440x900 and 1280x800 desktop
  (`browser-wind-bake-<theme>-<size>.png`) and browser app
  (`browser-wind-bake-web-<theme>-<size>.png`) shots in light and dark with the
  Wind bake and Growth bake rows on, plus `scene.json`. `tools/render_batch12.rs`
  draws the desktop shots.
- `docs/shots/age/` holds the age proof shots at 1440x900 and 1280x800 in dark
  and light: `age-growth-<theme>-<size>.png` with the Growth window and age
  preview strip open, `age-tree-<theme>-<size>.png` with the viewport scrub bar
  and Growth row, `age-forest-<theme>-<size>.png` with Forest mode Age spread,
  `age-bake-<theme>-1440x900.png` with the Output growth bake row and year
  readout, and `age-browser-<theme>-<size>.png` from the built browser app with
  the Growth window open on the stage and age previews, plus `scene.json`.
  `tools/render_age.rs` draws the desktop shots. The 0.9.0 shots show the
  Forest Growth row with the **Age spread** checkbox and the **Ages** line
  (**Youngest age** / **Oldest age**) reading in full at both sizes, and the
  oak with its ground props.
- `docs/shots/oak/` holds the 0.9.0 proof shots at 1440x900 and 1280x800 in
  dark and light for the desktop window (`oak-<theme>-<size>.png`), the
  browser app (`oak-browser-<theme>-<size>.png`), the headless render
  (`oak-render-1440x900.png`) and `scene.json`.

## Live growth controls and the growth scrub row (unreleased)

The **Live growth** window (the button beside **Growth window** in the Growth
row of the Generation panel) puts every growth and site control in one place:

| Row | Value | What it changes |
| --- | --- | --- |
| **Age** | years, 0 to max age | Plant age on the age curve; sets the stage and blend. |
| **Max age** | years | Species lifespan: the age at which Old begins. |
| **Growth rate** | 0.05 to 10 | How fast the age curve reaches old age. |
| **Light** | 0 to 1 | Sun exposure of the site; 0.5 is neutral, brighter sites grow faster. |
| **Moisture** | 0 to 1 | Soil moisture of the site; 0.5 is neutral. |
| **Nutrients** | 0 to 1 | Soil nutrients of the site; 0.5 is neutral. |
| **Temperature** | degrees C | Air temperature; 15 C is neutral, cold and hot sites grow slower. |
| **Slope limit** | degrees | Steepest slope that still grows; past it growth stops. |

While a slider or field is moving, the viewport previews the change at once
through the incremental refresh path. The Forest panel note reads **Live
preview** and a preview counter increments. When the drag or edit is released,
the app runs a settled rebuild and the note reads **Settled rebuild**, with
the tree count and time. Every row writes a real value: Age, Max age and
Growth rate also reach the Generation panel and file fields; Light, Moisture,
Nutrients and Temperature live on `Environment`; Slope limit is
`Environment::slope_limit`.

The **growth scrub row** at the bottom centre of the viewport has **Play
growth**, **Pause growth** and **Step** buttons beside the age track:

- **Play growth** walks the age from seed (0) to old age (max age) on the
  timeline, one preview step per tick, and restarts from seed when already at
  the end.
- **Pause growth** stops playback and settles the current age.
- **Step** moves to the next stage boundary (Sapling, Young, Mature, Old), then
  through tenths of the lifespan, and wraps to seed after old age.

**Age spread** (Youngest age to Oldest age) gives each forest tree its own age
from the forest seed, so one stand shows saplings next to old trees. Per
species, the age is clamped to that species' own lifespan: an age slider at
150 years grows a 320-year oak at 150 years and a 120-year hawthorn at 120
years.

Proof: `tests/live_growth.rs`:

- `sliders_preview_live_then_settle_and_every_control_is_wired` moves each
  control, checks the live preview updates the scene before release, checks
  the preview and settled notes, and checks every site value changes a real
  growth factor.
- `growth_scrub_plays_pauses_steps_and_age_spread_mixes_ages` plays, pauses
  and steps the timeline, and checks Age spread gives a range of ages.
- `live_growth_window_and_scrub_controls_are_on_screen` uses the real UI and
  checks Play growth, Pause growth, Step, Live growth, Growth rate, Max age,
  Nutrients, Moisture and Slope limit are on screen and Step moves the age.

Screenshots: `docs/shots/live-growth/live-growth-<theme>-<size>.png` at
1440x900 and 1280x800, light and dark.

## Incremental growth updates (unreleased)

Age, maximum age, growth rate, stage, stage blend and site growth speed now
refresh a built forest tree by tree. `ForestScene::refresh` compares the
resolved stage, blend and age per tree, so a tree whose resolved stage and
blend stay the same keeps its exact mesh bytes. A three-tree age change in a
500-tree forest answers under 100 ms; pure site-speed changes (temperature or
snow with a fixed stage) rebuild nothing. The Forest panel note shows the
rebuilt count, for example **Growth edit: rebuilt 3 of 500 trees in 3 tiles**.

Use **Full rebuild** when the change is not a pure function of the stored
generator output: variation settings, growth multiplier, LOD count,
billboards, tree count, area size, density, spacing, cluster settings, tilt,
species shares, sculpt, materials or season changes resample the scatter or
need new geometry. The hover text on the Forest panel note and **Full rebuild**
button says this. Full details are in [`INCREMENTAL.md`](INCREMENTAL.md), with
measured numbers in [`PERFORMANCE.md`](PERFORMANCE.md) and proof in
`tests/incremental_growth.rs`.
