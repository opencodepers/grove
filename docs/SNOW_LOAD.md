# Snow load

Snow load makes winter snow gather on upward-facing branches and leaf cards
and bend them down under its weight. Heavy snow droops the crown and thins the
outer leaves. It is off by default, and the weight is the season's snow amount
times the load slider, so it is zero in summer and zero when the season
amount is 0.

## Where the controls are

In the **Generation** panel, the **Snow** row sits directly under the
**Season** row.

| Control | Range | Meaning |
| --- | --- | --- |
| **On** (checkbox) | off / on | Master switch. Off keeps the old geometry in every season. |
| **Load** | 0 to 1 | How much of the season's snow becomes weight on the geometry. Default 0.6. |

The weight is `seasonal_snow(season, amount) * load`, clamped to 0 to 1. The
season's snow amount is set by the **Season** row (**Amount** slider, default
1.0); winter carries 0.85, the other seasons carry none, so the weight is 0
outside winter. Turning **On** while the current season has no snow selects
**Winter** (unless the season amount is 0). Turning the load off, choosing
summer, or setting Amount to 0 gives the old geometry exactly.

`TreeParams.snow` is saved with the plant and is skipped when it is at its
default, so old scenes, presets and species files load with the load off.
The setting round-trips in scenes and presets and is used by the forest
species setup (a species entry has its own snow setting on its parameters).

## How snow shapes a tree

The rules live in `src/tree/snow.rs` and run after sculpting, before the mesh
is read by the viewport, software preview, billboards and exports. Let `w` be
the weight, `H` the tree height and `lifted = (y - base) / H`.

- Bark and leaves droop down by `w * 0.16 * H * lifted^1.7`. The crown splays
  out by `1 + w * 0.08 * lifted`, as sagging branches spread.
- Upward-facing leaf cards (vertex normal Y above 0) sag an extra
  `w * 0.05 * H * lifted^1.2 * normal.y`, so cards with their face to the sky
  catch more snow. The card distortion is small; the load stays real geometry.
- The trunk base and the roots stay fixed. Wind pivots move down with their
  branches, so wind keeps bending about the loaded branch base.
- When the weight is over 0.5, outer leaf clusters thin out. The thinning
  factor is `((w - 0.5) / 0.5)` and the removal probability for a triangle is
  `thinning * 0.85 * outside^1.3`, where `outside` runs from 0 at half the
  crown radius to 1 at the outer edge. The roll is a deterministic hash of the
  leaf cluster and triangle, so the same mesh and weight always give the same
  result. A tree never loses all its leaves.
- The mesh bounds are recomputed from the deformed geometry.

At medium loads snow bends branches and leaf cards with almost no thinning;
heavy winter snow (weight near 0.85) also opens the outer crown. `forest.json`
does not add per-tree snow fields: the load is a setting of the plant or
species, not a per-tree site sample.

## What each output carries

| Output | What carries the snow load |
| --- | --- |
| Viewport (desktop and browser) | Bent bark and leaves and the thinner crown from the rebuilt per-species mesh. |
| Software preview (`grove render` and thumbnails) | The same snow-bent mesh and the snow cover from `snow` materials. |
| Billboards | Baked from the snow-bent mesh: lower world height, changed atlas. |
| glTF/GLB | The snow-bent geometry, the existing `snow` material for snowy triangles, and root `extras.grove.snow_weight` plus `extras.grove.snow`; bark and leaf materials also carry `extras.grove.snow_weight` and `extras.grove.snow`. |
| Forest GLB | The snow-bent per-tree geometry, `snow` materials per species, and `extras.grove.snow_weight` with the highest weight in the stand. |
| OBJ | The snow-bent geometry, `usemtl Snow` for snowy triangles, and header comments `# grove_snow_weight 0.xxxxx` and `# grove_snow 0.xxxxx` when a load applies. Forest OBJ writes the highest weight once in its header. |
| Wavefront MTL | The existing `Snow` material when the snow amount is above 0. |
| `forest.json` | No extra field; per-tree geometry in the exports and the species/plant snow settings carry it. |

The snow weight in the season step is shared by the app, `SceneFile`,
forest species setup and exports, so every path uses the same value.

## CLI and MCP

| CLI flag | MCP field | Range | Default | Meaning |
| --- | --- | --- | --- | --- |
| `--snow on|off` | `snow`, `snow_on`, `snowOn` | on / off | off | Turn the snow load on. |
| `--snow-load F` | `snow_load`, `snowLoad` | 0..1 | 0.6 | Snow load amount. |

`--snow on` without an explicit `--season` or `--season-amount` selects
winter when the current season carries no snow, as the panel does. An
explicit `--season summer --snow on` keeps summer and has zero weight.

Review URL:
`?preset=oak&season=winter&season-amount=1&snow=1&snow-load=0.8&theme=light`.
`?snow=1` alone selects winter through the same rule; `snow-load` without
`snow` turns the load on. Out-of-range values clamp to 0..1. The browser
export `grove_snow_smoke_test()` returns the shared smoke report as JSON.

## Proofs

- `tests/snow_load.rs`: off by default and old scenes; zero weight in summer
  and at season amount 0; deterministic droop of bark and leaves with the base
  fixed and roots untouched; heavier load droops more; heavy snow thins the
  outer leaves; software preview and billboard differences; GLB extras, `snow`
  material and differing geometry; OBJ comment and `usemtl Snow`; forest GLB
  and OBJ weight; scene round-trip; UI render option; CLI and MCP flags and
  exported GLB weight; the shared wasm smoke report.
- `tests/browser_snow_smoke.mjs`: calls `grove_snow_smoke_test()` in Chromium
  and opens the review URLs.
- `tools/render_snow.rs` (`cargo run --release --bin render_snow`) writes the
  desktop shots in [`docs/shots/snow-load/`](shots/snow-load/).

## Limits

- Snow load is a baked deformation at build time. It does not simulate
  snowfall accumulation over time, melting, branch breakage or spring
  recovery; the season's snow amount and the load slider set the pose.
- The load does not change the snow colour or snow cover amount; that stays
  the season's existing `snow` material value.
- All trees of one species in the instanced forest viewport share one loaded
  mesh, so they carry the same pose; species with their own snow settings get
  their own pose in exports and the per-tree paths.
- Leaves thin by cluster hash, not by a physical branch-load model.
- The snow weight is the same for all tree forms; there is no per-species
  snow stiffness.

## Snow crust (0.17.0)

Snow is more than a colour mix on upward faces. A snow crust sits as real
thickness on top of branches, twigs and leaf clusters:

- The viewport vertex shader lifts snow-bearing vertices along their normals
  (`snow_thickness`) and the fragment shaders draw a noisy white crust
  (`snow_cover_at`, `snow_layer`) with soft edges in world space, a bright top
  and blue shaded flanks. The cover is thicker on flat and windward faces and
  fades on steep and leeward faces; the shading uses the look's sun colour,
  intensity and shadows.
- `src/export/snow.rs` is the CPU twin: `snow_cover_cpu`, `snow_albedo_cpu` and
  `build_snow_crust` (prisms with bright tops and blue side walls). The software
  preview draws the crust triangles, glTF/GLB writes its own snow primitive with
  `COLOR_0` for bark and leaves, OBJ writes `o SnowBark` and `o SnowLeaves`
  under `usemtl Snow`, and billboards apply the same cover and albedo to their
  baked card.
- Evergreen species (`TreeParams.evergreen`, e.g. Scots Pine, fir, spruce,
  holly) keep their dark needles through winter and hold snow on top
  (`season::look_evergreen`, `seasonal_leaf_density_for`). Deciduous trees drop
  their leaves and show bare twigs.
- The snow load bend in `src/tree/snow.rs` is unchanged.

Proof: `tests/quality_batch13.rs` (snow cover rule, crust geometry on bark and
leaves, glTF/OBJ crust, preview and billboard white pixels, evergreen winter)
and the existing snow, season and blend tests. Shots:
`docs/shots/quality/snow-winter-*` and `snow-evergreen-*`.
