# Vegetation painting

Grove's paint brush places and removes trees on the ground in Forest mode. A
stroke is saved with the forest, so opening the scene, forest file or
`forest.json` again gives the same painted stand.

![The Paint tool in Forest mode, with the brush ring on the ground and a painted stroke](shots/paint/paint-1440x900.png)

## How to paint

1. Switch the Generation panel to **Forest**.
2. Open the **PAINT** section at the top of the Forest panel and press
   **Paint**. While Paint is on, a primary drag on the viewport ground paints.
   Right drag or middle drag still pans the camera and the wheel still zooms.
   Press **Stop paint** or **Esc** to stop; **Esc** also cancels the stroke in
   progress without saving it.
3. Pick **Add** or **Erase**.
4. Set the brush:
   - **Radius** is the brush radius on the ground, in meters (1 to 30).
   - **Density** fills the brush more or less densely (0.05 to 1). Higher
     density uses smaller candidate cells, so the same radius holds more
     trees.
   - **Scale** sets the scale of every tree the brush places (0.4 to 2).
   - **Rotation** sets the heading of every tree the brush places, in degrees
     around the vertical axis (0 to 360).
   - **Species** picks the species entry the Add brush places. With an empty
     species list the brush places the current tree. The species picker lists
     every entry in the mixed forest.
5. Drag on the ground. The ring shows the brush radius; the inner ring shows
   where the soft edge starts. A click paints one dab. Each drag is one stroke
   and one undo step: **Undo** / **Redo** in the Paint section, or the normal
   Undo / Redo (Ctrl+Z, Ctrl+Shift+Z) while in Forest mode.

## Soft edge

Pressure falls from 1 at the centre of the brush to 0 at the rim with
`falloff(t) = 1 - t²` where `t` is the distance from the brush centre divided
by the radius. A candidate tree in Add mode is placed when a seeded random
number for its cell is below the pressure at its position. An Erase stroke
removes a tree with the same rule: full pressure at the centre removes every
tree, and a thinning edge leaves some trees near the rim. The saved stroke
stores its seed, so replay gives the same result.

The brush places candidates on a world-aligned grid with seeded jitter. A
candidate on the outer edge of the drop-off is tested against the strongest
pressure from any point of the stroke, so a drag does not double-place trees
where two dabs overlap.

## Tiles and incremental updates

The forest is split into 8 m square tiles. A stroke only reads and writes the
tiles under the brush:

- `stroke_tiles` returns the tiles whose square meets the brush at any point
  of the stroke.
- `apply_stroke_to_tiles` changes only those tiles and returns the tiles whose
  trees changed.
- The app keeps the tile map (`forest_tiles`) and, on each stroke, rebuilds
  only the trees that were added or removed. Trees on untouched tiles keep
  their built meshes. The status line reports the tiles touched and the trees
  built.
- Undo restores the saved tile lists from before the stroke and rebuilds only
  those tiles' trees. Redo runs the same stroke again on the same tiles.

The proof tests check that untouched tiles are byte-for-byte equal, that a
brush touches only a small part of the forest's tiles, and that a far tree
outside the brush keeps its exact mesh across a stroke.

## Files

Forest files, saved scenes and presets hold the brush and the strokes:

```json
{
  "paint": {
    "mode": "add",
    "radius": 7.5,
    "density": 0.85,
    "scale": 1.15,
    "rotation": 30.0,
    "species": 1
  },
  "paint_strokes": [
    {
      "mode": "add",
      "radius": 7.5,
      "density": 0.85,
      "scale": 1.15,
      "rotation": 30.0,
      "species": 1,
      "seed": 12345,
      "points": [[-4.0, 4.0], [1.0, 5.0], [6.0, 3.5]]
    }
  ]
}
```

`paint_strokes` is empty and omitted when nothing is painted, so an old file
or an unpainted forest keeps its exact previous shape and order. When strokes
are present the forest is replayed tile by tile from the base scatter: Add
strokes append trees with painted index and seed offsets above the scatter
range, and Erase strokes remove trees under the brush with the soft edge.

`forest.json` carries the top-level `paint` brush, the `paint_strokes` array
and the full `forest` block. The `trees` array lists the painted result, with
tree names, species, positions, rotations and scales. `grove export
--forest-file painted.json` and `grove render --forest-file painted.json`
apply the strokes, and `forest.json` written beside the model can be loaded
again as a forest file; its strokes replay to the same trees. In the desktop
and browser apps, **File > Open** on an exported `forest.json` loads it as a
Forest scene, keeps the plant already loaded as the forest source and replays
the strokes to the same painted stand.

## Parity

| Capability | Desktop app | CLI and headless | Exports and files | Browser build |
| --- | --- | --- | --- | --- |
| Add and Erase brush on the ground | Paint tool in Forest mode, ring with soft-edge ring | Same file replay through `--forest-file` | n/a | Same app controls and viewport; shared Rust code |
| Radius, density, scale, rotation, species picker | Paint section sliders and species buttons | Stored in the forest file | `paint` block in forest, scene, preset and `forest.json` | Same controls |
| Undo and redo per stroke | Paint Undo / Redo and normal Undo / Redo | n/a | `paint_strokes` array | Same controls |
| Tiles updated locally | `forest_tiles` map, incremental scene update | Initial replay builds tiles once | n/a | Same app code |
| Reload applies the strokes | Open scene / forest file / `forest.json` | `--forest-file` on `export`, `render`, `atlas` | Scene, preset, forest and `forest.json` keep brush and strokes | Same open and export code |

### What is verified

- `tests/paint.rs` checks the falloff math and brush clamping, Add species,
  scale and rotation inside the radius, density, the soft edge, deterministic
  Erase, tile-local changes with untouched tiles equal, scene / preset /
  forest file / `forest.json` round-trips with replay, CLI export and
  headless render from a painted forest file, and the app's incremental
  update, far-tree mesh reuse, undo and redo.
- `docs/shots/paint/` holds the 1440x900 and 1280x800 app screenshots and
  `scene.json`. Both images were opened and checked.
- CI runs the full test suite, the desktop release build, and the wasm32
  browser build. The Pages workflow rebuilds and deploys the browser site from
  the same commit.

### What is not verified here

- **Browser runtime.** The browser build is compiled by the same wasm check
  and Pages build as the desktop code, but this repository has no automated
  browser interaction test. Painting uses the shared Rust app code and file
  writers, and browser scene open uses the same `open_scene_text` path.
- **Large painted forests.** The tile cache keeps unchanged tree meshes, but
  flattening the tile map visits every tree on each stroke. A forest at the
  5000-tree limit repaints slowly because uploading the combined draw groups
  touches every tree, even though only brush tiles are resampled.

## Ground cover painting

The same brush paints ground species as well as trees. In the **PAINT**
section of the Forest panel the target row has **Trees** and **Ground**. With
**Ground** selected the brush keeps its **Add** / **Erase** mode, radius,
density, scale and rotation, and the species row switches to **Ground
species**: Grass, Flowers, Moss, Ferns and Bushes. Trees are not touched while
the target is Ground.

- **Add** fills the brush along the stroke on a jittered grid, places the
  chosen ground species with the brush scale, rotation and `paint.target`
  colour variation, and uses the same soft falloff: pressure is 1 at the
  stroke centre and 0 at the rim, so the edge thins out. Painted plants sit on
  the terrain height.
- **Erase** uses the same falloff and thins out the plants under the stroke,
  seeded so the same stroke removes the same plants again.
- Ground strokes store in `forest.ground_paint_strokes` as
  `GroundPaintStroke` values (mode, radius, density, scale, rotation,
  species, seed, points). `forest.paint_target` and
  `forest.ground_paint_species` store the panel choice.
- One drag is one stroke and one undo step; the paint undo stack holds tree
  and ground strokes together.
- The base ground layer (see [`GROUND.md`](GROUND.md)) still grows first when
  it is on; painted strokes layer on top of it. Painted ground also grows on
  bare ground with the base layer off.
- The viewport draws the painted layer through the forest instance groups:
  one `ground_<kind>` group per painted kind, with the kind colour material.
  The GLB export carries the same `ground_<kind>` nodes, meshes and
  materials; the OBJ export includes the ground layer.

`forest.json` writes top-level `ground_paint_strokes`,
`ground_paint_species` and `paint_target` as well as the same fields inside
its `forest` block. Scenes, presets and forest files round-trip the strokes;
reloading a painted forest replays the same ground plants.

Review URL:
`?mode=forest&paint-target=ground&ground-species=flowers&ground-paint-demo=1`
(the demo stroke is for review and paints one wavy stroke through the stand).
`grove_ground_paint_smoke_test()` in the wasm module checks Add falloff,
Erase, the viewport groups and the `forest.json` round-trip.

Proof: `tests/ground_paint.rs` checks the Add brush species, radius and
falloff, the second-species stroke, deterministic Erase with its soft rim,
unchanged trees, `forest.json` and scene round-trips with replay, the viewport
groups, the GLB ground nodes, and the app's ground stroke, viewport update,
undo and redo. Browser smoke: `tests/browser_ground_paint_smoke.mjs`.
Screenshots and `scene.json`: `docs/shots/ground-paint/`.
