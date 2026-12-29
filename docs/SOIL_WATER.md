# Soil and water fields

The soil and water fields sit under the forest. They give every ground point
a soil depth, a soil quality and a water table depth, from either a seeded
procedural field or three greyscale image maps. Trees on shallow, poor or dry
ground grow slower, stay shorter, carry thinner leaves and stop almost
entirely on the worst ground. The feature is off by default, so old forests
keep the exact same trees.

## Where the controls are

In Forest mode, the **SOIL & WATER** group sits in the Forest panel under
**COMPETITION** and above **EXPORT**.

| Control | Range | Meaning |
| --- | --- | --- |
| **On** (checkbox) | off / on | Master switch. Off returns height, leaf density and growth speed to 1. |
| **Seed** + **New** | integer | Seed of the procedural field. Image maps ignore it. |
| **Scale** | 4 to 200 m | Feature size of the procedural field. |
| **Depth min / Depth max** | 0.05 to 3 m | Shallowest and deepest soil depth. |
| **Quality min / Quality max** | 0 to 1 | Poorest and richest soil quality. |
| **Water min / Water max** | 0 to 5 m | Shallowest and deepest water table below ground. Shallow is wet. |
| **Depth map / Quality map / Water map** | image path | Greyscale PNG, JPEG or GIF maps. Empty uses the seeded field. Black is the minimum, white the maximum; for the water map black is the shallowest, wettest table. |
| **Preview** | Depth / Quality / Water | Small map of the chosen field across the forest area. |

The preview reuses the heat-map drawing of the Ground cover window: red is 0
and green is 1. For depth and quality, red is the low end (shallow, poor) and
green the high end (deep, rich). For water the value is inverted so green is a
shallow, wet water table and red is a deep, dry one.

## How the field shapes a tree

Each ground point gives one sample: depth (m), quality (0 to 1) and water
table depth (m). The response rules in `src/tree/soil.rs` are shared by the
forest, the exports, the previews and the tests:

- Soil depth scales growth from 0.25 m down to 0.06 m. At 0.08 m and below
  the ground stops the tree.
- Soil quality scales growth through `0.35 + 0.65 * quality`, so poor ground
  gives about a third of the growth of rich ground.
- A water table deeper than 0.6 m dries the site out linearly; at 2.5 m and
  deeper the ground stops the tree. A water table at 0.6 m or shallower is
  fully wet and does not limit growth.
- Growth speed is the product of the three factors, clamped to 0.12 to 1.0
  for a growing tree and to 0.04 (`STOP_SPEED`) for a stopped tree.
- Final height factor is `0.55 + 0.45 * raw_speed` (0.55 to 1.0), or 0.3 when
  stopped.
- Leaf density factor is `0.5 + 0.5 * raw_speed` (0.5 to 1.0), or 0.25 when
  stopped.
- Growth speed feeds the same age curve as adaptive growth, competition and
  the environment, so a slow tree also stays younger for the same age.

The height factor scales the above-ground bark and leaf meshes (and slightly
narrows the spread; roots stay on the ground). The leaf factor drops whole
leaf clusters by a deterministic hash of the cluster index and the tree seed,
so a tree never loses all its leaves. `forest.json` writes a `soil` block on
every tree: `depth`, `quality`, `water_table`, `growth_speed`,
`height_factor`, `leaf_density` and `stopped`.

## What each output carries

- **Viewport (instanced forest)**: per-instance height and crown width come
  from the soil factors in the instance data (`GpuInstance::from_tree`). The
  instanced viewport shares one mesh per species and LOD, so it shows the
  smaller, narrower tree; the real leaf-cluster thinning is in the per-tree
  LOD meshes.
- **Per-tree LOD meshes, software preview, billboard builds and exports**:
  the real scaled, leaf-thinned geometry.
- **glTF/GLB**: the reshaped geometry, so the file differs from soil off.
- **`forest.json`**: the root `soil` block and per-tree `soil` values (also
  on dead trees when competition is on).
- **Scenes, presets and forest files**: `ForestParams.soil` round-trips
  unchanged. Default settings are skipped when saving, so old files load with
  soil off.
- **Roots on terrain**: soil does not touch root placement; roots still follow
  the heightfield and underground obstacles.

## CLI, MCP and browser review

CLI (`grove new`, `grove export`, `grove render-preview`):

```text
--soil on|off
--soil-seed N
--soil-scale M
--soil-depth-min F --soil-depth-max F
--soil-quality-min F --soil-quality-max F
--soil-water-min F --soil-water-max F
--soil-depth-map PATH --soil-quality-map PATH --soil-water-map PATH
```

MCP: `soil`, `soil_seed`, `soil_scale`, `soil_depth_min`, `soil_depth_max`,
`soil_quality_min`, `soil_quality_max`, `soil_water_min`, `soil_water_max`,
`soil_depth_map`, `soil_quality_map`, `soil_water_map` (camelCase aliases
work too).

Browser review URL example:

```text
?mode=forest&soil=1&soil-seed=41&soil-scale=18&soil-depth-min=0.08&soil-depth-max=1.8&soil-quality-min=0.2&soil-quality-max=0.9&soil-water-min=0.35&soil-water-max=2.2&soil-preview=quality&forest-count=10&forest-width=20&forest-depth=20&forest-spacing=0.7&forest-age=42&forest-seed=41
```

The wasm module exports `grove_soil_smoke_test()`; the browser smoke script is
`tests/browser_soil_water_smoke.mjs`.

## Limits

- The instanced viewport does not drop individual leaf cards on its own; it
  shows the soil height and a narrower crown. The thinned leaf mesh appears in
  per-tree LOD meshes, previews, billboards and exports.
- Image maps are sampled across the forest rectangle and clamp at the edge.
  Paths are desktop file paths; the browser build reads empty paths and falls
  back to the seeded procedural field.
- `soil` belongs to the forest site. Species entries do not have their own
  soil preferences; all species in the stand read the same field.
- The water field is a depth, not a flow simulation: it does not flood, erode
  or change over time.

## Proof and screenshots

- `tests/soil_water.rs` (8 tests): off default and old forests unchanged,
  procedural determinism and seed/scale response, image maps and fallback,
  smaller trees with thinner leaves on shallow ground, software preview and
  GLB differences, billboards, `forest.json` per-tree soil, roots on terrain,
  scene round-trip, and CLI/MCP snake_case flags.
- Unit tests in `src/tree/soil.rs`: defaults, shallow/dry stop rules,
  procedural field, image maps and clamping.
- Browser smoke: `tests/browser_soil_water_smoke.mjs`.
- Screenshots: `docs/shots/soil-water/` (desktop and browser, 1440x900 and
  1280x800, light and dark).
