# Node shader system

Grove has a built-in node shader editor for the **bark**, **leaf** and **snow**
materials. You connect nodes with wires on a canvas. The viewport, the software
preview, the billboard bake and every export use the same graph. The editor is
in the app, in the **Shader** sub-tab of the Materials page, and in the browser
build from the same Rust code.

## Where to open it

1. In the right column, open **Materials**.
2. Click the **Shader** sub-tab (after Settings, Cutouts, Meshes and UV Areas).
3. Pick the target: **Bark**, **Leaf** or **Snow**.
4. Click **New graph** for a plain colour and roughness graph, **Use preset**
   for the built-in graph, or **Open editor** for the node canvas window.

The Shader window has a node palette on the left, the canvas, the selected
node's values below it, and the glTF export report on the right. The sub-tab
shows the same report, so you can read it without opening the window.

## Canvas controls

- **Add a node:** click its name in the **Nodes** palette.
- **Select a node:** click it. Its values appear under the canvas.
- **Move a node:** drag it.
- **Wire two nodes:** drag from an output socket (right side of a node) to an
  input socket (left side) of another node. A wire is only made when the two
  sockets have the same type (colour, float or normal) and no loop forms.
- **Select a wire:** click it.
- **Delete:** with the pointer over the canvas, press Delete or Backspace. It
  removes the selected wire, or the selected node and its wires. The Output
  node stays.
- **Pan:** drag the empty canvas. **Zoom:** mouse wheel over the canvas.

Every edit is written straight into the scene materials, so the viewport shows
the new look on the same frame. The billboard bakes again when a graph changes.

## Nodes and sockets

Every node has typed sockets: **colour** (green), **float** (blue) or
**normal** (amber). The Output node has four inputs: **Base Colour** (colour),
**Normal** (normal), **Roughness** (float) and **Translucency** (float). An
unlinked input keeps the plain material value.

| Node | Inputs | Outputs | What it does |
| --- | --- | --- | --- |
| Colour | none | Colour, Alpha | A flat sRGB colour and alpha. |
| Texture | none | Colour, Alpha | An image from `assets/` or a picked path, with Tiling and Tint. With no image it samples the built-in checker. |
| Noise | none | Value, Colour | Procedural noise: Perlin, Ridged, Cellular or Value, with Scale, Detail and Seed. Colour varies from dark to light; Value is the 0..1 pattern. |
| Gradient | Factor (float) | Colour | A two-colour gradient: Vertical, Radial, Diagonal or Normal Up, with Start, End, Position and Amount. Factor from 0 to 1, or an open input, gives the blend. |
| Mix | A (colour), B (colour), Factor (float) | Colour | Blends A into B by Factor with mode Mix, Add, Multiply, Screen or Overlay. |
| Fresnel | Normal (normal) | Factor | View-angle term with Power, Bias and Strength. Drives a Mix factor or another float input. |
| Translucency | Colour (colour) | Translucency, Colour | Light through a leaf: Strength and Warmth. Wire Translucency to the Output Translucency input; Colour is a warm-tinted copy of the input. |
| Normal | Normal (normal), Height (float) | Normal | Bends a normal by a bump pattern or a map image: Strength, Bump, Scale and Map. |
| Roughness | Value (float) | Roughness | A roughness value from 0.02 to 1 with optional procedural Variation and Scale. A constant value exports exactly. |
| Snow | Base (colour), Normal (normal) | Cover, Colour | Snow on upward-facing surfaces: Colour, Amount and Threshold. Cover is the amount at the sample; Colour is Base mixed to the snow colour. |
| Output | Base Colour, Normal, Roughness, Translucency | none | The material channels. |

The built-in presets:

- **Bark**: Colour, Gradient, Noise → Mix → Output Base Colour; Roughness with
  variation → Output Roughness; Normal bump → Output Normal.
- **Leaf**: Colour, Gradient, Noise → Mix → Output Base Colour; Roughness with
  variation; Translucency → Output Translucency.
- **Snow**: Colour and Noise → Mix → Snow → Output Base Colour; Roughness →
  Output Roughness. The Snow node sets the cover amount and snow colour.

## Saving

`materials.shaders` holds three optional graphs: `bark`, `leaf` and `snow`.
They save in scene files, species files, presets and forest files. An empty
set is not written, so older files keep the same shape. A scene without
`shaders` loads with no graphs and uses the plain material settings.

A single graph can also be saved and loaded as JSON (`ShaderGraph::to_json`,
`ShaderGraph::load`, CLI `--shader-graph FILE`). A saved graph file has
`target`, `nodes` and `links`. A graph loaded for a different target is
refused with a clear message unless `--shader-target` names that target.

## Live preview and rendering

The graphs shape the look in four places:

- **Viewport (desktop and browser)**: each graph compiles to a `ShaderLook`
  (base colour, secondary colour, noise strength and scale, gradient strength
  and mode, roughness, translucency, normal strength, snow amount and colour).
  The WGSL viewport shader applies the graph colour, the noise/gradient layer,
  the roughness sheen and the snow cover and colour.
- **Software preview (`grove render`)**: each triangle is evaluated from its
  mean UV, normal and height, then shaded as before.
- **Billboard bake**: the same per-triangle evaluation feeds the baked image.
- **Forest preview (`grove render` in Forest mode)**: each tree's graph shapes
  its triangles before snow.

Some graphs also change how much of a material is drawn: a positive Snow graph
amount sets the snow cover and a snow graph sets the snow colour.

## Export limits and the report

glTF has no node graph. Only two things travel to glTF exactly as they are:

1. **Base Colour** fed directly by a **Colour** node, or left unlinked (the
   plain material colour is used).
2. **Roughness** fed directly by a **Roughness** node with zero variation, or
   left unlinked.

Every other reachable node is **dropped** and the material is **baked**. The
baked base colour and roughness come from evaluating the graph at the
canonical sample (up 0.35, 0.5 and height 0.5). The frames also hold the full
graph JSON, so nothing is lost.

Drops are written in every place an export can be read, never silent:

- **glTF/GLB**: `extras.grove.shader` on the bark, leaf and snow materials has
  `target`, `exportable`, `baked`, `baseColor`, `roughness`, `translucency`,
  `snow`, `dropped` (each with `node`, `label`, `reason`), `report` and
  `graph`. `baseColorFactor` and `roughnessFactor` hold the baked values.
- **OBJ/MTL**: the material has the baked `Kd` and `Ns`, plus comment lines
  `# grove_shader <target> exportable true|false`,
  `# grove_shader <target> roughness ...`, `# grove_shader <target>
  translucency ...` and one `# grove_shader <target> dropped <node> (<label>):
  <reason>` line for every drop.
- **Export report text**: `Materials::shader_report_lines()` returns one
  summary line per graph and one `drop <label> (<node>): <reason>` line per
  drop. The CLI `new`/`export` output, the app Output log, the browser export
  log, the Shader sub-tab and the Shader window all show these lines.
- **Forest GLB**: each species material pair carries the same extras block and
  baked factors as the single-tree export. The snow material takes the snow
  graph's colour, roughness and extras.
- **Translucency**: glTF has no translucency property. The value is stored in
  `extras.grove.shader.translucency` and as `# grove_leaf_translucency` in the
  MTL; the Translucency node is listed as a drop.

What each non-exportable node becomes:

| Node | Export handling |
| --- | --- |
| Noise, Gradient, Mix, Fresnel | Baked into `baseColorFactor` (and roughness); listed as drops. |
| Texture | Not bound to glTF; a baked colour tint is used and the node is listed. Set the Materials bark or leaf texture to get `baseColorTexture`. |
| Normal | Not written as `normalTexture`; bump is baked into previews and listed in `extras`. |
| Translucency | Stored in `extras.grove.shader.translucency` and MTL comments; listed. |
| Roughness with variation | Baked to a constant `roughnessFactor`; listed as `Roughness variation`. |
| Snow | Baked into the baked base colour, snow cover amount and the `snow` material colour; listed. |

## CLI and MCP

Flags on `new`, `export`, `render` and `atlas`:

- `--shader-preset bark|leaf|snow`: load the built-in graph for that material.
- `--shader-graph FILE`: load a graph JSON file.
- `--shader-target bark|leaf|snow`: the material the graph and value flags act
  on (default `bark`).
- `--shader-colour R,G,B` (or `--shader-color`, or `#rrggbb`): set the graph
  base colour.
- `--shader-roughness 0..1`: set the graph roughness.
- `--shader-noise 0..1`: set the noise blend; adds Noise, Gradient and Mix
  nodes when the graph has none.

MCP `new_tree`, `export`, `render_preview` and `preset_save` take the same
options as `shader_graph`, `shader_target`, `shader_preset`, `shader_colour`
(also `shader_color`, or a `[r,g,b]` array), `shader_roughness` and
`shader_noise`; camelCase spellings are accepted too.

Example:

```bash
grove new --preset oak --shader-preset bark --shader-colour 0.7,0.3,0.2 \
  --shader-roughness 0.4 --shader-noise 0.5 --out oak.json
grove export oak.json --format glb --out oak.glb --shader-target leaf \
  --shader-preset leaf
grove render oak.json --out oak.png --size 1280x800 --shader-preset snow
```

## Browser build

The browser build compiles the same Rust code: `src/tree/shader.rs`, the UI
Shader sub-tab and Shader window, `src/ui_render.rs` (through the shared app),
and `src/web_export.rs` for the export report lines. The wasm module exports
`grove_shader_smoke_test()`. It runs preset round trips, evaluation, the live
preview pixel change, and the export reports in wasm and returns JSON. The
wasm32 check runs in CI.

## Tests and proof images

- `tests/shaders.rs`: graph JSON round trip and scene save; evaluation of every
  node kind, link type checks and cycle refusal; a real GPU renderer check that
  changing a Colour node and adding Noise each change shaded pixels; glTF and
  OBJ exports with (exact) and without (baked, with drops) exportable nodes;
  software preview, billboard, CLI and MCP options.
- `docs/shots/shaders/`: 1440x900 and 1280x800 screenshots of the Shader window
  over a live viewport preview, and `scene.json` with the three graphs and
  their export reports.
