# Competition over time

Competition over time lets a forest thin itself as it grows. It is off by
default, so old forests look the same and scatter on the earlier path.

## Controls

**Forest panel > COMPETITION**:

| Control | Range | Default | What it does |
| --- | --- | --- | --- |
| **On** | off / on | off | Turns the stand simulation on. Off keeps every tree alive with shade 0 and speed 1. |
| **Strength** | 0 to 1 | 0.60 | How strongly shade slows the smaller tree. |
| **Shading** | 0 to 1 | 0.60 | How strongly close neighbours in the same canopy layer shade each other. |
| **Die-out** | 0 to 1 | 0.55 | Shade a tree can take before it dies out. 1 turns die-out off. |
| **Shade tol.** (per species) | 0 to 1 | 0.50 | In the species editor: a tolerant species (`1`) stands more shade, an intolerant one (`0`) dies sooner. |

When competition is on and the forest has at most 800 trees, a caption under
the sliders reads the stand, for example `Stand: 24 of 36 trees survive · 0.21
mean shade`.

## How the stand simulates

`src/tree/competition.rs` runs a one-year time step from year 0 to the oldest
target age. Trees come from the existing forest seed, scatter positions, ages
and canopy layers.

- Canopy layer comes from the species entry (`layer`), else from `tree_age` and
  the height curve (`CanopyLayer::for_height`).
- Neighbours within reach (`3 + 0.42 * (h1 + h2)` metres, up to 18 m) shade
  each other. Trees in the same canopy layer cast full shade; an emergent tree
  shades a canopy tree at 0.45 and anything lower at 0.2. A taller tree shades
  a shorter one fully; two neighbours of nearly equal height crowd each other
  at 35 percent.
- Shade slows growth (`speed = 1 - strength * 0.72 * shade`, clamped to 0.1 to
  1). The smaller tree therefore stays behind while the taller one keeps most
  of its growth.
- A tree dies when its shade reaches its die-out threshold
  (`die_out * (0.55 + 0.9 * tolerance)`, clamped to 0.03 to 1; die-out 1 turns
  death off). The species' `competition_tolerance` is used when set, else the
  forest default tolerance.
- Dead trees leave the stand; surviving trees are re-evaluated without them, so
  survivors keep more room and light. The final pass records each tree's shade,
  survival, competition growth speed, canopy layer and height.
- The same seed and settings always give the same stand. A small deterministic
  per-tree seed offset spreads the starting growth of equal-aged trees.

The simulation only returns per-tree records. It does not rebuild the whole
forest: `ForestScene::refresh` keeps the existing 8 m tile reuse and rebuilds
only trees whose age, stage, survival or shade result changed. One age change
in a 36-tree stand rebuilds about 6 trees in 5 tiles.

## Where the result reaches

| Surface | Result |
| --- | --- |
| Viewport | Dead trees leave the forest scene; survivors use the competition growth speed in their age curve. Instanced groups and 8 m tile refresh work as before. |
| Software preview / headless render | The `ForestScene` composed for the preview has the same survivors and stages. |
| Billboards | Far survivors drop to billboards as before; thinned trees get no billboard. |
| glTF / GLB | The forest GLB has one node per survivor, so dead trees and their geometry are absent. |
| `forest.json` | Root `survivors` count and `competition` block; every scatter tree has `survival` (`true` or `false`) and `shade` (0 to 1). Dead trees are written with their species, position, rotation, scale, seed step, `survival: false` and shade. |
| Saved files | `ForestParams.competition` round-trips in scene, forest file and preset files; skipped when at the default so old files are unchanged. `ForestSpecies.competition_tolerance` is clamped to 0..1 and defaults to 0.5. |
| Browser | Same Rust simulation and shared viewport/export path. Wasm export `grove_competition_smoke_test()`; review URL `?mode=forest&competition=1&competition-strength=0.85&competition-shading=0.9&competition-die-out=0.2&forest-count=24&forest-width=26&forest-depth=26&forest-spacing=0.55&forest-age=45&forest-seed=41`. |

## CLI and MCP

```
grove new --preset oak --forest --forest-count 48 --forest-width 34 --forest-depth 34 \
  --competition on --competition-strength 0.8 --competition-shading 0.85 \
  --competition-die-out 0.3 --competition-tolerance 0.5 --out scene.json
```

Flags on `new`, `export`, `render`, `atlas` and MCP `new_tree`, `export`,
`render_preview`: `--competition on|off`, `--competition-strength`,
`--competition-shading`, `--competition-die-out`, `--competition-tolerance`.
MCP snake_case names: `competition`, `competition_strength`,
`competition_shading`, `competition_die_out`, `competition_tolerance` (camel
case aliases also work). Setting any of them switches the scene to Forest mode.

`set_param` is for single-tree parameters; competition settings live on the
forest and use the flags above or the Forest panel.

## Proof and shots

- `tests/competition.rs` (8 tests): off by default; determinism from the seed;
  smaller same-layer tree shaded more and slower; die-out threshold, tolerance
  and survivor space; viewport/GLB/software preview/billboard/`forest.json`;
  8 m tile reuse on one age change and one delete; CLI and MCP flags.
- `tests/browser_competition_smoke.mjs`: runs `grove_competition_smoke_test()`
  in Chromium against the wasm build and opens review URLs, including clamped
  out-of-range values.
- Desktop shots: `tools/render_competition.rs` writes
  `docs/shots/competition-over-time/` at 1440x900 and 1280x800, light and dark,
  for competition off, default on and a sharper thinning pass; the same folder
  has browser shots from the wasm build.

## Rough edges

- The stand simulation is a yearly model with a simple crown-reach rule. It is
  deterministic and fast, not a full light or biomass model; very small seeded
  offsets can change which tree of an equal-aged pair wins.
- Competition runs from the forest seed and the forest tree actions; changing a
  paint stroke or one species entry in the middle of a stand can change several
  neighbour results, so the tile refresh rebuilds those affected trees rather
  than only the edited one.
- `forest.json` dead trees carry their final shade and survival, not the year
  they died; `died_year` is kept on the simulation record in Rust.
- The browser cannot build a 50-tree mature oak stand in a low-memory headless
  WebGL session; review URLs use smaller counts, and the browser smoke test runs
  the stand and exports on a 36-tree grid through the wasm smoke export.
