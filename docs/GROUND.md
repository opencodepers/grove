# Ground ecosystems

Grove Forest mode can grow a ground layer under the trees: grasses, flowers,
moss, ferns and bushes. The layer comes from one seed and a short species
list, so the same forest and the same settings always give the same ground.

![The Ground row of the Generation panel and a forest with grasses, flowers, moss, ferns and bushes at 1280x800](shots/ground/ground-1280x800.png)

## The Ground row

In Forest mode the Generation panel (the Forest panel) has a **Ground** row
under **Growth**:

- **On** / **Off** grows or hides the ground layer. Off keeps the forest and
  the exported model exactly as they were.
- **Seed** sets the ground seed. Every placement, kind, height, turn and
  colour comes from it, so the same seed and settings always give the same
  ground.
- **Density** (0 to 1) fills the forest floor more or less densely.
- **Height** (0.2 to 2.5) multiplies the height of every ground plant.
- **Colour** (0 to 1) is the per-plant colour variation around each kind's
  base colour. At 0 every plant uses the exact kind colour.
- **Patches** (0 to 1) gathers plants into beds and lets one kind dominate a
  bed. At 0 the cover is even and kinds follow their shares alone.
- **Clearings** (0 to 1) leaves patches of bare ground.

The layer covers the forest area (`width` by `depth`) and stands on the
forest ground: flat or heightfield. It does not resample trees and a brush
paint stroke does not move ground plants.

## Species settings and seeds

Every ground kind has a `GroundSpecies` entry:

| Field | Meaning |
| --- | --- |
| `kind` | `grass`, `flowers`, `moss`, `ferns` or `bushes` |
| `share` | Relative share of the mix, 0 to 1. 0 turns the kind off |
| `seed` | The kind's own seed, mixed with the ground seed |
| `size` | Size multiplier of the kind, 0.3 to 2.5 |
| `color` | Base colour of the kind, sRGB |

The defaults give shares 0.40 grasses, 0.14 flowers, 0.20 moss, 0.14 ferns
and 0.12 bushes. An empty `species` list means those five defaults. Entries
are saved in the forest block in fixed kind order, so a shuffled list still
grows the same ground. The same `seed` and species settings give the same
plants at the same places with the same shapes and colours.

## Saved files

The ground layer lives in the forest block as `ground_layer`:

```json
"ground_layer": {
  "on": true,
  "seed": 2718,
  "density": 0.6,
  "height": 1.0,
  "color_variation": 0.35,
  "patches": 0.5,
  "clearings": 0.25,
  "species": [
    { "kind": "grass", "share": 0.4, "seed": 11, "size": 1.0, "color": [0.36, 0.56, 0.20] }
  ]
}
```

It saves in scenes, reusable presets, forest files and `forest.json`. A
forest that never turned the ground on keeps the old file shape: the default
off layer is left out of the file.

## Exports

The forest GLB carries the ground in the same file with its own materials and
nodes. Each kind with plants gets one node, one mesh and one material named
`ground_grass`, `ground_flowers`, `ground_moss`, `ground_ferns` or
`ground_bushes`. The material uses the kind's base colour and `doubleSided`.
The mesh holds `POSITION`, `NORMAL`, `TEXCOORD_0` and `COLOR_0`; the colour
values are the per-plant variation multipliers, so the exported ground keeps
the same colour variation as the viewport. Both the separate-mesh route and
the shared-mesh route (`forest shared`) include the ground. The browser export
uses the same Rust builder.

The OBJ forest export does not include the ground layer yet; use GLB for
ground.

## CLI and MCP

```
grove new --preset oak --forest --ground on --ground-seed 321 --out wood.json
grove export --species oak --forest-file wood.json --format glb --out forest.glb
grove render --species oak --forest-file wood.json --out wood.png
```

| CLI flag | Meaning |
| --- | --- |
| `--ground on\|off` | Turn the ground layer on or off |
| `--ground-seed N` | Ground seed |
| `--ground-density N` | Density, 0 to 1 |
| `--ground-height N` | Height multiplier, 0.2 to 2.5 |
| `--ground-color N` (or `--ground-colour N`) | Colour variation, 0 to 1 |
| `--ground-patches N` | Patches, 0 to 1 |
| `--ground-clearings N` | Clearings, 0 to 1 |

Any ground flag other than `--ground off` puts the scene in Forest mode.
`new`, `export`, `render` and `atlas` accept the flags. MCP `new_tree`,
`export`, `render_preview` and `save_preset` take the same fields:
`ground`, `ground_seed`, `ground_density`, `ground_height`, `ground_color`,
`ground_patches` and `ground_clearings`.

## Parity

| Capability | Desktop app | CLI and headless | Exports and files | Browser build |
| --- | --- | --- | --- | --- |
| Five ground kinds from one seed | Ground row and Forest viewport | Same generator through scene and forest files | Scene, preset, forest and `forest.json` keep `ground_layer` | Same app controls and renderer |
| Density, height, colour variation, patches, clearings | Ground row sliders | `--ground-density`, `--ground-height`, `--ground-color`, `--ground-patches`, `--ground-clearings` | Saved in every file | Same controls |
| Species settings and seeds | Saved in the forest block; seeds in the Ground row | Forest file `ground_layer.species` | Fixed kind order, deterministic | Same data |
| Own materials and variation in GLB | Viewport draws each kind as its own group | `export --format glb` writes `ground_<kind>` nodes, meshes and materials with `COLOR_0` | Normal and shared routes | Browser `forest.glb` carries the same nodes and materials |
| Reproducible on reload | Opening a scene, preset or `forest.json` grows the same ground | Same replay | Same seed and settings give the same layer | Shared code |

### What is verified

- `tests/ground.rs` checks determinism from the seed, heightfield placement,
  all five kinds and their meshes, species shares/size/colour overrides,
  height scaling, colour variation, density, patches, clearings, scene and
  preset round-trips, the app's ground update without resampling trees, CLI
  flags and export, MCP fields, and the ground nodes, materials and
  `COLOR_0` in the GLB on both mesh routes.
- `docs/shots/ground/` holds the 1440x900 and 1280x800 app screenshots and
  `scene.json`. Both images were opened and checked.
- CI runs the full test suite, the desktop release build and the wasm32
  browser build. The Pages workflow rebuilds the deployed site from the same
  commit.

### What is not verified here

- **Browser runtime.** The browser build is compiled and deployed, not driven
  by an automated browser test in this repository. Its ground row, viewport
  draws and GLB export use the shared Rust code listed above.
- **OBJ ground.** The ground layer is exported in forest GLB only, not in the
  forest OBJ.
- **Per-kind UI.** The Ground row edits the seed and the shared sliders;
  per-kind share, size, seed and colour are edited in the forest file
  `ground_layer.species` list.
- **Wind.** Ground plants are still; the wind bends trees only.
- **Dense forests.** The ground layer caps its candidate grid near 3400 cells,
  so a very large forest has a coarser ground spacing.

## Ground props (single tree)

Around a single tree, Grove scatters grass tufts and rocks on the ground at the
trunk base. **Props** on the Roots row of the Generation panel opens the
**Ground props** controls in the Generation scroll area; **On** / **Off** turns
the props on or off and **Settings** hides the controls without turning the
props off.

| Control | Range | Default |
| --- | --- | --- |
| Props | on or off | on |
| Seed | 0 to 999,999 | 7 |
| Grass species | Meadow grass, Tall fescue, Bent grass, Wood sedge | Meadow grass |
| Grass tufts | 0 to 400 | 260 |
| Grass radius | 0.5 to 16 m | 5.6 |
| Grass height | 0.05 to 1.2 m | 0.50 |
| Rock species | Limestone, Sandstone, Granite, Slate | Limestone |
| Rocks | 0 to 60 | 18 |
| Rock radius | 0.5 to 16 m | 5.8 |
| Rock size | 0.08 to 1.5 m | 0.62 |

The grass species differ in blade count (7 to 12), blade width, arch and
colour: Meadow grass is soft green and the default, Tall fescue is dry and
upright, Bent grass is fine and short, and Wood sedge is dark and arching. The
rock species differ in stone colour and flatness: Limestone is pale grey,
Sandstone warm and layered, Granite a round speckled boulder and Slate flat
dark plates. The scatter is seeded and deterministic: the same seed and
settings give the same ground every time. Every mesh carries its colour in
vertex colours, so grass draws through the leaf shader and rocks through the
bark shader with its stone detail.

Files and exports:

- The scene JSON stores the settings as `ground_props` (`on`, `seed`, `grass`,
  `grass_count`, `grass_radius`, `grass_height`, `rock`, `rock_count`,
  `rock_radius`, `rock_size`). A scene saved before ground props existed loads
  with the default props on; out-of-range values are clamped on load.
- The desktop viewport and the browser build draw the same seeded meshes, and
  changing a control rebuilds only the props, not the tree.
- `grove render` and the app's previews draw the props on the ground under the
  tree.
- glTF/GLB export writes `ground_grass` and `ground_rocks` nodes with
  `COLOR_0` colour on plain white materials. OBJ export writes `GroundGrass`
  and `GroundRocks` materials. CLI `export` and `render` read `ground_props`
  from the scene file.
- In Forest mode the scene stores default props; the forest ground layer
  below covers the ground there.

Proof: `tests/ground_props.rs` checks the seeded build and species, defaults
and bounds, scene save and load (including old scenes without the field), the
props in the headless render, the OBJ materials, the glTF nodes and `COLOR_0`,
the browser export path and the viewport drawing the props and following their
settings. `docs/shots/oak/` holds the screenshots.

## Painted ground species

Ground cover can also be painted with the forest brush. In the Forest panel's
**PAINT** section choose **Ground** as the target and pick a **Ground species**
(Grass, Flowers, Moss, Ferns or Bushes); Add places that species along the
stroke with the same falloff as tree painting and Erase thins it out. The
base layer described above still grows first when it is on, and painted
strokes layer on top of it; with the base layer off, only the painted plants
grow. Strokes store in `ground_paint_strokes` inside the forest, scenes,
presets and `forest.json`, and the painted kinds draw through the viewport
`ground_<kind>` instance groups and the GLB `ground_<kind>` nodes. Details and
limits are in [`PAINT.md`](PAINT.md); proof in `tests/ground_paint.rs`.

## Ground cover and ground material (0.17.0)

- Grass tufts use five-row curved blades with per-blade colour variation and
  straw accents (`src/tree/props.rs`, `src/tree/ground.rs`); clover patches and
  leafy rosettes are scattered with the grass, and rocks are lumpy boulders with
  noise that sit in the soil with a grounded base.
- The Ground props group of the Generation panel has **Grass density**, **Rock
  scatter** and **Ground colour** controls. Scene JSON stores them in
  `ground_props` (`grass_density`, `rock_scatter`, `ground_color`, plus the
  clover and rosette counts). CLI: `--grass-density`, `--rock-scatter`,
  `--ground-material-colour r,g,b`. MCP: `grass_density`, `rock_scatter`,
  `ground_material_colour`. Review URL: `?grass-density=0.8&rock-scatter=0.5`.
- `GroundProps::tuft_count` and `placed_rock_count` report the counts, and the
  new ground draws in the viewport, software preview, glTF/GLB and OBJ.
- Proof: `tests/ground_props.rs`, `tests/ground.rs`, `tests/quality_batch13.rs`.
