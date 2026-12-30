# Seasons

A season changes how a plant looks without touching its base colours or base
leaf density. The same tree, species or forest can be shown as Spring, Summer,
Autumn or Winter, or as a blend between two neighbouring seasons.

Summer is the neutral season: its tints are 1, its density is 1 and its snow is
0. A plant that has never been given a season looks exactly as it did before
seasons existed.

## The four looks

| Season | Leaf tint (sRGB multiply) | Leaf density | Bark tint (sRGB multiply) | Snow |
| --- | --- | --- | --- | --- |
| Spring | 1.10, 1.18, 0.78 | 85% | 0.98, 1.00, 0.96 | 0% |
| Summer | 1.00, 1.00, 1.00 | 100% | 1.00, 1.00, 1.00 | 0% |
| Autumn | 2.05, 0.72, 0.40 | 90% | 0.97, 0.93, 0.88 | 0% |
| Winter | 1.10, 0.68, 0.52 | 12% | 0.80, 0.84, 0.92 | 85% |

- **Leaf and bark colours** are multiplied channel by channel in sRGB and
  clamped to 0 to 1. Non-finite values never leak into a colour.
- **Leaf density** multiplies the base density, so the same plant can move from
  85% in Spring to 12% in Winter. Density 0 keeps no leaf triangle at all.
- **Snow** lands on upward-facing leaf cards and branches. A surface catches
  snow by its normal: below 0.20 up nothing sticks, above 0.85 up it catches the
  full cover, and in between it ramps smoothly. Cover is `curve * snow * 0.88`,
  where `curve` is a smoothstep over the normal height. Undersides stay clear.
  Snow is snow-white in the viewport, the software preview and the exports; the
  renderer mixes it in linear light, and the OBJ and glTF writers use the same
  sRGB colour (`0.90, 0.93, 0.98`).

## Blend amount

The amount slider runs from 0 to 1. `0` is the previous season in the year and
`1` is the selected season; values in between mix the two looks.

| Selected season | 0 is | 1 is |
| --- | --- | --- |
| Spring | Winter | Spring |
| Summer | Spring | Summer |
| Autumn | Summer | Autumn |
| Winter | Autumn | Winter |

Colour, leaf density and snow all blend by the same amount. Endpoints return
the exact season look, and a non-finite amount behaves like 1.

## Per-species and per-season colour overrides

A season's tint multiplies the base colour. A palette entry replaces the result
with an absolute colour for that season, so an oak and a maple can have
different autumn leaves while sharing the same season rules.

Overrides live in `season_colors` on `Materials`, and travel with a species,
scene, forest entry and preset. Each season takes an optional `leaf` and
`bark` sRGB colour; a missing field keeps the tinted base colour.

```json
"season_colors": {
  "autumn": {
    "leaf": [0.8, 0.3, 0.1],
    "bark": [0.42, 0.32, 0.23]
  }
}
```

The palette applies to the chosen season before blending. Overrides for other
seasons do nothing to the current one, and an empty palette is left out of the
file.

## In the app

- **Generation panel, Season row.** Four buttons, Spring, Summer, Autumn and
  Winter, select the season. The **Amount** slider sets the blend from the
  previous season (0) to the selected one (1) and prints the value. The row sits
  at the top of the Generation panel.
- **Season window.** The **Season window** button, or **Season** in the toolbar,
  opens a window with the same tree in all four seasons side by side. Each view
  is drawn by the real wgpu viewport pipeline from the same base parameters,
  base materials, growth and shared framing; it is not a flat swatch. The
  selected season has a highlight, and the current blend is printed below. The
  previews refresh when the base tree, base materials or growth change.
- **Editing the base.** The colour pickers and leaf density controls edit the
  base colour and base density. The Season row applies the season on top, so
  changing the base while Winter is selected keeps Winter's density multiplier
  and tint.
- **Saving.** Scene, species and preset files save the base colours, the base
  density, the season, the amount and the palette. Opening the file applies the
  season once, not twice.
- **Forest mode.** The forest's season and amount apply to every tree; a
  species entry can override the season and amount for its own trees. A forest
  export uses the same rules per tree.

## In files

Species files, scene files, forest files and presets carry `season` and
`season_amount`:

```json
"season": "Autumn",
"season_amount": 0.6
```

- `Season` serializes as `Spring`, `Summer`, `Autumn` or `Winter`. The command
  line and `forest.json` use the lowercase ids `spring`, `summer`, `autumn`,
  `winter`; `fall` is accepted as an alias of Autumn when reading.
- A forest preset and a forest file carry the forest's `season` and
  `season_amount`, and each species entry may carry its own `season` and
  `season_amount`.
- A forest export writes `season` and `season_amount` at the top of
  `forest.json` and on every tree entry.
- Missing season fields load as Summer and amount 1, so old files keep their
  look.

## Command line and MCP

`grove new`, `grove export`, `grove atlas` and `grove render` all accept:

| Flag | Meaning |
| --- | --- |
| `--season spring\|summer\|autumn\|winter` | The season to apply. `fall` is accepted. |
| `--season-amount 0..1` | Blend from the previous season (0) to this one (1); default 1. |

```sh
grove render tree.json --season autumn --season-amount 0.7 --out autumn.png
grove export tree.json --format glb --season winter --out winter.glb
grove new --preset oak --season autumn --season-amount 0.6 --out oak_autumn.json
grove render forest.json --season winter --season-amount 0.8 --forest --out forest_winter.png
```

With a forest file, no `--season` flag keeps the forest's own season. A bad
season name fails with `Cannot read --season '...'. Use spring, summer, autumn
or winter.`; an amount outside 0 to 1 fails with a line about
`--season-amount`.

MCP tools take `season` and `season_amount` (or `seasonAmount`) on `new_tree`,
`export`, `atlas` and `render_preview`; forest options work the same way.

## Render and export

The same seasonal tree and seasonal materials reach every output:

- **Viewport.** The wgpu shader receives the seasonal leaf and bark colours and
  mixes snow on upward-facing bark and leaf fragments.
- **Software preview.** Headless renders (`grove render` and the preview in
  tests) use the seasonal parameters and materials and blend snow by vertex
  normal, so Winter gains white cover and drops leaves.
- **glTF/GLB.** The `leaves` and `bark` materials carry the seasonal colours.
  When snow is present, the file adds a `snow` material and extra primitives
  for the snowy triangles; without snow the material list and mesh output are
  unchanged. A forest GLB adds `snow` after the per-species material pairs, and
  a baked atlas GLB adds it after `bark` and `leaves`.
- **OBJ/MTL.** Snowy triangles use `usemtl Snow` and the MTL gets a
  `newmtl Snow` block with the snow colour when the snow amount is above 0.
  Forest OBJ uses the largest snow amount of its trees.
- **LODs, billboards and collision.** A single-tree export applies the season
  to every LOD, billboard and collision file it writes. A forest export applies
  each tree's resolved season. Billboards bake the seasonal tree and its snow.

## Browser build

The browser app uses the same season data, the same viewport shader and the
same OBJ/glTF writers, so the viewport and browser downloads show the selected
season and snow. The Season window's four GPU previews are a desktop-only
feature today: in the browser the window explains that the previews render on
the desktop build and the viewport shows the selected season. See
[`PARITY.md`](PARITY.md) for the per-surface comparison.

## Proof

- Tests: `tests/seasons.rs` covers the season look and blend math, tint
  clamping, palette overrides, leaf density at 0 and 1, round-trips in species,
  scenes, presets and forest files, glTF and OBJ snow, forest exports, the CLI,
  a headless render of each season, the real GPU four-season renderer, the
  Season window previews and the app's season state round-trip.
- Screenshots: `docs/shots/seasons/seasons-1440x900.png`,
  `docs/shots/seasons/seasons-1280x800.png` and the four-season strip
  `docs/shots/seasons/season-comparison.png`, with `scene.json` recording the
  preset, blend and palette. Regenerate them with
  `cargo run --release --bin render_seasons`.

## GPU season blend (viewport transition)

Changing season in the viewport no longer jumps. The season buttons start a
blend from the old season to the newly selected one, and the **Season blend**
slider (0 to 1, next to **Season** in the Generation panel) scrubs the same
blend by hand or holds it mid-way for a screenshot. `season_blend_seconds`
(default 1.5 s) is the animation time; 0 settles at once.

`SeasonBlend` in `src/tree/season.rs` holds the two season looks (leaf and
bark sRGB colours with palette overrides, leaf density and snow, resolved at
the season Amount slider) and a 0..1 amount. `SeasonBlend::new` builds the
endpoints with `season_colours` and `look_at`, and `look()` is the expected
linear mix. The app writes the blend into the same uniform the wind uses
(`ForestWindUniform` gains `s_leaf_from`, `s_leaf_to`, `s_bark_from`,
`s_bark_to` and `s_blend`), so one uniform write per frame drives the
transition. The viewport fragment shader converts the endpoint colours to
linear light, mixes them by the amount, multiplies the leaf material by the
mixed tint and the snow by the mixed snow amount, and drops each leaf fragment
by the same screen-space hash noise as the LOD dissolve when the noise is
above `mix(density_from, density_to, t)`. While the blend runs the viewport
shows a base-density tree built once; no vertex buffer is rebuilt or uploaded
as the amount moves. Tree edits, a mode switch to Forest and the end of the
animation settle the season on the normal seasonal mesh.

| Surface | Behaviour |
| --- | --- |
| Viewport | Season buttons animate Autumn -> Winter etc. over `season_blend_seconds`; the **Season blend** slider scrubs 0..1; mid-blend frames are the shader mix |
| Scene files | `season_blend` and `season_blend_seconds` save and load (defaults 1.0 and 1.5); `preview_scene()` applies the mix to `season_amount` |
| Exports | glTF/GLB, OBJ, LOD sets, billboards and forest exports always write the settled season |
| Headless render | `grove render --season-blend 0.5` draws the CPU reference of the mix |
| CLI and MCP | `--season-blend 0..1`, `--season-blend-seconds 0..10`; MCP `season_blend` / `seasonBlend`, `season_blend_seconds` / `seasonBlendSeconds` |
| Browser | Same scene state, query parameters `?season-blend=0.5&season-blend-seconds=1.5`, shared shader, and `grove_season_blend_smoke_test()` |

Proof: `tests/season_blend.rs` (5 tests) checks the CPU reference, the scene
preview against the settled export, GPU readback frames at 0.25, 0.5 and 0.75
whose kept pixels equal the expected mix and whose dropped pixels match the
hash mask, an app animation whose mesh bytes stay identical across frames, and
the CLI and MCP fields; `tests/browser_season_blend_smoke.mjs` runs the wasm
check in Chromium. Shots: `docs/shots/season-blend/`.

Limit: the in-viewport GPU blend is a single-tree feature. Forest mode
settles its season on its next rebuild, and exported shaders and the software
preview use the CPU season Amount mix rather than a per-frame uniform.
