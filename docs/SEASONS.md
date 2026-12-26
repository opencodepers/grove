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
