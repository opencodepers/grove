# Node shader graph

The node shader editor builds the bark, leaf and snow materials as a graph of
nodes joined by wires. A graph is saved with the scene materials
(`materials.shaders` in scenes, species, presets and forest files), evaluated
in software for previews and export baking, compiled into a small look for the
real-time viewport shader, and written to glTF/OBJ with an export report.

Open the editor from the Materials page (`Shader` tab). The Target row picks
**Bark**, **Leaf** or **Snow**.

## Wires and sockets

Every socket carries one of three kinds, shown by its colour:

| Kind | Carries | Socket colour |
| --- | --- | --- |
| Value | One float | Info text colour |
| Colour | RGB and alpha | Accent colour |
| Normal | A unit surface normal | Warning text colour |

A wire joins sockets of the same kind. An input takes one wire; an output can
feed several inputs. A wire that would make a loop is refused.

## Node kinds

The palette lists 24 node kinds:

| Node | Inputs | Outputs | Job |
| --- | --- | --- | --- |
| Colour | none | Colour, Alpha | A flat colour and alpha |
| Texture | optional UV | Colour, Alpha | An image sampled at UV, times a tint |
| Noise | optional UV | Value, Colour | Perlin, Voronoi, Ridged or Clouds pattern |
| Gradient | Factor, optional UV | Colour | Vertical, radial, diagonal or normal-up gradient |
| Mix | A, B, Factor | Colour | Mix, Add, Multiply, Screen or Overlay blend |
| Fresnel | Normal | Factor | View-angle fresnel factor |
| Translucency | Colour | Translucency, Colour | Light through a leaf |
| Normal | Normal, Height | Normal | Bend a normal from a map or bump pattern |
| Roughness | Value | Roughness | Roughness with optional noise variation |
| Snow | Base, Normal | Cover, Colour | Snow cover on upward-facing surfaces |
| Mapping | optional UV | UV | Scale, offset and rotate the UV coordinate |
| Curvature | Normal | Factor | Side-facing and ridge curvature from the normal and UV |
| Ambient Occlusion | none | Factor | Reads the baked AO value (`ShadeContext::ao`) |
| Object Random | none | Factor | Deterministic per-plant value plus offset |
| Height Gradient | none | Factor | Height between two bounds in metres (`ShadeContext::height_m`) |
| Color Ramp | Factor | Colour | Piecewise blend across 2 to 8 stops |
| Add | A, B | Value, Colour | Value A plus value B |
| Multiply | A, B | Value, Colour | Value A times value B |
| Power | Base, Exponent | Value, Colour | Base raised to the exponent |
| Clamp | Value | Factor | Clamp a value between a low and a high bound |
| Separate Colour | Colour | R, G, B | Split a colour into three values |
| Combine Colour | R, G, B | Colour | Join three values into a colour |
| Bump | Normal, Height | Normal | Bend the normal from a height value and distance |
| Output | Base Colour, Normal, Roughness, Translucency | none | The material channels |

Texture, Noise and Gradient take an optional UV colour input so a Mapping node
can drive their coordinates. Unlinked inputs use the node's own stored fields.
Ramp stops are edited in the node inspector: each stop has a position from 0
to 1 and a colour, with **Add stop** and a remove button (two stops stay).

## Surface sample

Software evaluation and `evaluate_triangle` fill a `ShadeContext`:

- `uv`, `normal`, `view`, `light`, `height` (0 at the roots, 1 at the top);
- `height_m`: height above the ground in metres (triangle centroid Y);
- `ao`: baked ambient occlusion, 1 for an open surface;
- `random`: per-plant random value in 0 to 1;
- `fallback`: the material's base colour;
- `front` and `snow`.

Ambient Occlusion reads `ao`; Object Random reads `random`; Height Gradient
reads `height_m`. The viewport, software preview and billboard bake pass these
values per plant and per vertex; meshes without an AO bake read 1, so old
plants look the same.

## Canvas controls

- **Pan**: drag empty canvas space.
- **Zoom**: mouse wheel, or the **Zoom -** and **Zoom +** buttons (0.45 to 1.8).
- **Move**: drag a node. Dragging a selected node moves every selected node.
- **Select**: click a node or a wire. Shift+click adds or removes a node from
  the selection.
- **Box select**: turn on **Box select** and drag on empty canvas, or hold
  Shift and drag. Every node inside the box is selected.
- **Wire**: drag from an output socket to an input socket. An output can feed
  several inputs; a new wire into an occupied input replaces the old wire.
- **Delete**: removes the selected wire, or every selected node except Output.
- **Tidy layout**: arranges every node in columns by dependency depth and rows
  by node order, with Output in the last column. All nodes and wires are kept.
- **New graph**, **Use preset** and **Remove graph** act on the current target.

The palette is a scroll area, so all 24 kinds stay reachable in a small
window. Saving a graph keeps every node, link and position; loading clamps
values and drops only links to missing nodes.

## Export report

glTF carries a graph exactly only when the Output base colour comes straight
from a Colour node and roughness comes straight from a constant Roughness
node. Every other reachable node is baked into the exported base colour,
roughness, translucency and snow, and must be reported.

`ShaderExportReport` carries:

- `exportable`: true when there are no drops;
- `baked`: true when any node was baked;
- `exact_nodes`: the nodes glTF carried exactly, as `Label (kind)`;
- `dropped`: every baked node with its `node`, `label` and `reason`;
- `summary` and `lines()`: a summary line, one `exact ...` line per exact
  node and one `drop Label (kind): reason` line per baked node.

`to_json` writes the same into `extras.grove.shader`: `exportable`, `baked`,
`exact`, `bakedNodes`, `dropped`, `report` and the full `graph`. The software
preview, billboard bake and exports evaluate the whole graph, so baked nodes
still change the result; the report never hides a node that glTF cannot hold.

## Proof

`tests/shader_depth.rs` checks the 24-kind palette, software evaluation of
Mapping, Curvature, Ambient Occlusion, Object Random, Height Gradient, Color
Ramp, Add, Multiply, Power, Clamp, Separate Colour, Combine Colour and Bump,
evaluation through `evaluate_triangle`, exact and baked export report fields
and text, full JSON round trips of every kind and of a `ShaderSet` in a scene,
and Tidy layout keeping every node and wire in bounds. `tests/shaders.rs`
keeps the older graph, renderer, preview, billboard and CLI/MCP checks.

## Limits

- glTF and OBJ do not carry a procedural graph: non-constant graphs are baked
  to a constant colour/roughness at a canonical sample and reported. Only
  constant Colour and Roughness nodes are exact.
- Value math nodes (Add, Multiply, Power, Clamp) work on values. Use Mix for
  colour addition and multiplication.
- Color Ramp stops are constant colours with linear interpolation; there are
  no procedural stop textures.
