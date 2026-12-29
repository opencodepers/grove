# Leaf mesh editor

The Leaf mesh editor draws or picks a leaf outline and a leaf texture, builds
a real leaf mesh from it, and puts it on the current plant. The generator
builds every leaf from that outline, so the custom leaf reaches the viewport,
the Leaf atlas, the software render, the billboard bake, glTF/GLB, OBJ/MTL and
saved files. The leaf keeps the size, fold, thickness and stem from the Leaf
page; the editor changes the outline and the leaf texture only.

## Use it

1. Open the editor from **Window > Leaf mesh editor**, or from the **Leaf**
   page with the **Leaf mesh editor…** button in the **Shape** group header.
   The window opens on the current custom leaf, or on the species' built-in
   leaf shape.
2. Pick a start in **Built-in shapes**: the atlas holds the eight leaf
   outlines (**Oval**, **Heart**, **Maple**, **Needle**, **Fan**, **Oak**,
   **Lance** and **Sawtooth**) drawn with the real leaf outlines. Click one to
   load it into the canvas as editable points. Your typed name and picked
   texture stay.
3. Draw or change the outline on the 316 px canvas:

   - **Point**: click around the leaf to add corner points.
   - **Curve**: click to add points; the outline is smoothed into a curve.
   - **Lasso**: drag a freehand loop around the leaf; the loop is simplified
     to points and smoothed.
   - **Edit**: drag a point to move it. Click a point and press **Delete
     point** (or the Delete/Backspace key) to remove it.

   **Clear canvas** starts an empty drawing. An outline needs 3 to 96 points
   and a real area; deleting stops at 3 points and adding stops at 96.
4. Pick a **Leaf texture** swatch:

   - **Species** keeps the leaf texture of the species material as it is.
   - **Classic leaf** uses the shipped `assets/textures/leaf.png`.
   - **Veined**, **Gold** and **Frost** use the built-in generated textures
     `builtin:leaf_veined`, `builtin:leaf_gold` and `builtin:leaf_frost`.

   Picking a preset sets the leaf texture on the species material at once,
   so the viewport, the Leaf atlas and the exports use it. **Species** leaves
   the material texture unchanged.
5. Read the **Leaf name** field and the readout under it: outline points,
   triangles per leaf and the outline area as a share of the leaf square.
6. Press **Apply to species**. This writes `TreeParams.custom_leaf` and the
   picked texture on the plant, and the button shows **Applied**. **Remove
   custom leaf** drops the custom leaf and returns the species to its
   built-in shape. Choosing a built-in shape chip on the Leaf page while a
   custom leaf is on removes the custom leaf and selects that built-in shape
   in one step.
7. **Save to library** stores the drawing. Each library row has **Load** and
   **Delete**. Saving under a name that already exists replaces that shape.
   On the desktop shapes live in `grove_leaves/<slug>.leaf.json`; in the
   browser build they live in browser storage under `grove_leaf_shapes_v1`.

Applying a shape, picking a texture, removing the custom leaf and switching
to a built-in shape are each one undo step, shared with the window's undo and
redo stack.

## File format

A custom leaf lives in `TreeParams.custom_leaf`. The field is skipped in
saved files when it is empty, so plants without a custom leaf write exactly
as before:

```json
"custom_leaf": {
  "name": "Star leaf",
  "points": [[0.0, -0.5], [0.14, -0.32], [0.42, -0.38], [0.27, -0.14], [0.5, 0.0]],
  "smooth": true,
  "texture": "veined"
}
```

- `points` is the closed outline in normalized leaf space: x is width and y
  is length, both from -0.5 to 0.5, in drawing order, 3 to 96 points.
- `smooth` closes the outline as a curve through the points. Each drawn
  point yields a peak and a valley in the built outline, so 16 drawn points
  build a 32-point outline.
- `texture` is `species` (or empty) to keep the material texture, or one of
  `classic`, `veined`, `gold` and `frost`. The material stores the matching
  path: `assets/textures/leaf.png` or `builtin:leaf_veined`,
  `builtin:leaf_gold`, `builtin:leaf_frost`.

Every loader calls `CustomLeafShape::clamped`: it drops non-finite points
and repeated points closer than 0.004, clamps both axes to -0.5 to 0.5, keeps
at most 96 points, clamps the name to 48 characters and falls back to
`Custom leaf` when the name is empty, and turns an unknown texture id into
`species`. A shape with fewer than 3 points or an area below 0.01 is not
usable and is rejected by Apply and by the library.

Each library file is `{ "version": 1, "shape": { ... } }` with the same
shape object. Files that do not parse as that format are skipped when the
library lists, and deleting a name that is not in the library reports an
error.

## Where custom leaves apply

- **Viewport**: the generator builds the leaf mesh from the outline for every
  LOD. Wood, leaf placement, leaf count and the random stream stay the same
  as the built-in leaf; the model polygon count shows the new leaf cost. In
  the review tree the oak leaf mesh grows from 183,840 to 551,520 triangles
  (12-point outline to 32-point smooth star, 30 triangles per leaf).
- **Scene, species and preset files**: `custom_leaf` and the picked material
  texture are saved, loaded and clamped, and a rebuild gives the same leaf
  mesh. Forest trees and individuals carry their plant's `TreeParams`, so the
  custom leaf travels with them.
- **Software render and billboard bake**: both read the same generated
  `TreeMesh`, so the custom outline and texture change the offscreen render
  and the billboard image.
- **glTF/GLB and OBJ/MTL**: the larger leaf mesh adds vertices, UVs and
  triangles, and the OBJ leaf atlas PNG uses the picked texture.
- **Leaf texture**: presets resolve through the shared asset resolver
  (`assets/textures/leaf.png` and `builtin:leaf_*`), so the viewport, the
  leaf atlas, the software render and the exporters all load the same image.
- **Browser build**: the same Rust generator, editor and asset resolver run
  in wasm. The shape library uses browser storage, and the browser smoke
  export runs the same report as the desktop proof.

## Limits

- One custom leaf per plant. Every leaf of that plant uses the same outline
  and the same texture preset; there is no per-leaf texture painting.
- The texture choices are the species texture plus four built-in textures.
  **Classic leaf** is the shipped image and **Veined**, **Gold** and
  **Frost** are generated 128 px images; the editor does not load arbitrary
  leaf images.
- Leaf size, fold, thickness and stem stay on the Leaf page. A custom leaf
  only changes the outline and the leaf texture.
- A custom leaf uses the real leaf mesh path even on a species that normally
  draws leaf cards, so it costs more leaf triangles than a small card.
- Forces (**Bend**, **Twist**, **Gravity** and the rest) run on the built
  leaves, so they bend the custom leaves together with the rest of the
  plant.
- The browser shape library stays in that browser profile. The desktop files
  in `grove_leaves/` are the way to move shapes between machines.

## Review options

The browser build and `render_ui` accept a leaf editor state for review
images and smoke checks:

- URL: `?window=leaf-editor&leaf-drawn=star&leaf-texture=veined&leaf-apply=1&leaf-demo-library=1&theme=light`
  opens the editor on the drawn star leaf with the Veined texture applied
  and two shapes in the library. Other parameters: `page=Leaf` (any Studio
  page label), `leaf-preset=maple`, `leaf-texture=classic|veined|gold|frost`,
  `leaf-apply=1` and `leaf-demo-library=1` (saves `Star leaf` with Gold and
  `Lance leaf` with Frost to browser storage).
- Desktop tool: `render_ui --page Leaf --leaf-editor --leaf-preset maple`,
  with `--leaf-drawn`, `--leaf-texture gold`, `--leaf-apply` and
  `--leaf-demo-library` as needed.
- Shot tool: `cargo run --release --bin render_leaf_mesh_editor` writes the
  desktop set into `docs/shots/leaf-mesh-editor/`.

## Proof

- `tests/leaf_mesh_editor.rs` (6 tests):
  - the drawn star leaf changes the viewport mesh, keeps the bark exact,
    grows every leaf to the custom outline, and reaches the software render,
    glTF/GLB, OBJ/MTL, the OBJ leaf atlas PNG, the billboard bake, and scene
    and species files with an exact rebuild;
  - the shape library saves, lists, replaces by name, loads, deletes, skips
    hostile files and reports errors for bad input and missing names;
  - the shared smoke report passes on the desktop with a temporary library;
  - each texture preset is a real, distinct image and builds a real atlas;
  - the app applies a shape and a texture with undo and redo, removes the
    custom leaf, refuses a second Apply with no change, switches built-in
    shapes, enforces the 3-point minimum, and keeps the material texture when
    **Species** is picked;
  - a saved shape reloaded from the library builds the same leaf mesh.
- `src/tree/leaf_shape.rs::smoke_report()` runs the same checks in the
  desktop test and through the wasm export `grove_leaf_mesh_smoke_test()`;
  `tests/browser_leaf_mesh_smoke.mjs` calls it in the built browser app,
  checks oak leaves 183,840 to 551,520 triangles, three other forms (palm,
  bamboo, bluebell), 300 changed software pixels, a larger and different GLB
  of 54,248,708 bytes, 12,539 changed texture pixels and the library round
  trip, then opens the review URL and checks that the two demo shapes persist
  in browser storage.
- Shots: `docs/shots/leaf-mesh-editor/` (desktop, 1440x900 and 1280x800,
  light and dark) and `docs/shots/leaf-mesh-editor/web/` (browser, same sizes
  and themes). Four desktop states are shown: the editor on a drawn star leaf
  with the Veined texture applied and two saved library shapes, the editor on
  the Maple built-in outline, the applied custom leaf on the Leaf page, and a
  crown close-up with the Gold texture. Three browser states are shown: the
  editor on a drawn star leaf, the editor on the Maple outline, and the
  applied leaf.
