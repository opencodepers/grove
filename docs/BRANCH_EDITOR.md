# Branch editor

The Branch editor makes hand-placed edits on top of a generated plant. Pick a
generated branch or a leaf cluster in the viewport, then hide it, move it,
scale it or swap its leaf mesh. The edits are saved with the plant and stay
when the plant is rebuilt, rendered, exported or reopened.

## Use it

1. Open the **Branch editor** section in the **Properties** panel of a single
   plant. It is shown for every plant; forest mode uses its own selection
   tools.
2. Press **Branch tool**. In the viewport, click a branch (the wood) or a
   leaf cluster (the leaves). A ring marks what is picked, and the panel
   names it, for example `Branch 2` or `Leaf cluster on branch 12`.
3. Edit the picked part:
   - **Hide branch** / **Hide leaves** removes that branch with every branch
     and leaf that grows from it, or removes only the leaves on that branch.
   - **Move X**, **Move Y**, **Move Z** move the picked part by up to 3 m on
     each axis. A branch moves with its whole subtree and its leaves; a leaf
     cluster moves about its own centre.
   - **Scale** grows or shrinks the picked part from 0.25x to 3x about its
     base (branch) or centre (leaf cluster).
   - **Leaf mesh** (leaf clusters only) replaces the species leaf on that
     cluster with a real leaf mesh of another shape, or returns it to
     **Species leaf**.
4. **Reset override** drops the edit on the picked part. **Clear all** drops
   every override on the plant. **Clear pick** keeps the edits and removes
   the ring.

Each action is one undo step, shared with the rest of the window (**Edit >
Undo** and **Redo**). A slider drag counts as one step. The panel also has
**Undo** and **Redo** buttons.

Picking works on the real mesh: branches whose tubes have a parent are
pickable, while the trunk and the main stems of palms, shrubs, grasses and
flowers are not, so the trunk and the base of the plant always stay put.
Hidden tubes are removed before the mesh is built, so a hidden branch has no
vertices to pick again until it is shown again through undo, reset or clear.
Loading another species, preset or scene clears the pick.

## File format

Overrides live in `TreeParams.overrides`. The field is skipped in saved files
when it is empty, so plants without hand edits write exactly as before. Each
entry names a target, a branch tube id and the edit:

```json
"overrides": [
  { "target": "branch", "branch": 2, "hidden": true },
  {
    "target": "leaf_cluster",
    "branch": 12,
    "hidden": false,
    "offset": [0.4, 0.2, 0.1],
    "scale": 1.2,
    "leaf_shape": "maple"
  }
]
```

- `branch` is the branch tube id from the generator, parent first. A
  `branch` override controls that tube and every tube and leaf that grows
  from it. A `leaf_cluster` override controls only the leaves on that tube.
- `offset` is in metres and clamps to -6 to 6 per axis; `scale` clamps to
  0.25 to 3. `leaf_shape` uses the built-in shape ids (`oak`, `maple`,
  `needle`, `lance`, `sawtooth`, and the rest of the leaf atlas).
- Inactive entries (nothing hidden, no offset, scale 1, no leaf shape) are
  dropped when a plant is saved or sanitised.

## Where overrides apply

- **Viewport**: the mesh is rebuilt from the parameters, so the edit shows
  at every LOD and in the model polygon count.
- **Species, scene and preset files**: `overrides` is saved and loaded in
  `.scene.json`, `.species.json` and `.preset.json` files.
- **Software render and billboard bake**: both read the same generated
  `TreeMesh`, so a hidden or moved branch and a swapped leaf cluster change
  the offscreen render and the billboard atlas.
- **glTF/GLB and OBJ/MTL**: exports use the generated mesh; hidden geometry
  is absent and moved or scaled geometry lands in the exported bounds.
- **Forest**: every tree carries its plant's overrides into its mesh, its
  forest GLB and its `"overrides"` array in `forest.json` (one entry per
  tree, skipped when empty).
- **Browser build**: the same Rust generator and app run in wasm. The
  browser smoke export runs the same report as the desktop proof.

## Limits

- Forces (**Bend**, **Twist**, **Gravity** and the rest) run after the
  overrides, so a force can bend a moved branch a little; the edit is still
  applied at the branch before the force pass. Turn the forces off when you
  need exact geometry.
- Tube ids belong to the plant's structure. Changing the seed, the branch
  counts or the generator in a way that renumbers tubes re-targets the
  override; overrides are meant for the plant they were placed on.
- A forest tree picks its LOD from its bounds, so moving a branch far enough
  to change the tree's screen size can change which LOD a forest tree uses.

## Review options

The browser build and `render_ui` accept a branch editor state for review
images and smoke checks:

- URL: `?branch-tool=1&branch-pick=branch:2&branch-offset=0.7,0.35,0.15&branch-scale=1.3`
  or `?branch-tool=1&branch-pick=leaf:12&branch-leaf=maple`; add
  `&branch-hide=1` to hide the picked part and `&theme=light|dark`.
- Desktop tool: `render_ui --branch-tool --branch-pick branch:2
  --branch-offset 0.7,0.35,0.15 --branch-scale 1.3` (also `--branch-hide`,
  `--branch-leaf maple`).
- Shot tool: `cargo run --release --bin render_branch_overrides` writes the
  desktop set into `docs/shots/branch-overrides/`.

## Proof

- `tests/branch_overrides.rs` (6 tests):
  - a hidden branch removes its whole subtree and its leaves, leaves the
    trunk and other branches exact, and tube 0 overrides are ignored;
  - a moved branch carries its subtree and leaves by the exact offset, sets
    the new bound, and scaling grows the subtree diameter by the factor;
  - leaf cluster hide, move, scale and leaf mesh swaps reach only their own
    leaves;
  - the hidden and moved branch reach the software render, the billboard
    bake, glTF/GLB, OBJ, the forest meshes, the forest GLB and
    `forest.json`;
  - overrides round-trip in scene, species and preset files, and inactive
    entries, clamps and skipped empty fields behave;
  - the real app picks a branch and a leaf cluster through the viewport,
    hides, moves, scales, swaps leaves, resets, clears, and undoes and redoes
    one step per action.
- `src/tree/overrides.rs::smoke_report()` runs the same checks in the
  desktop test and through the wasm export
  `grove_branch_overrides_smoke_test()`; `tests/browser_branch_overrides_smoke.mjs`
  calls it in the built browser app and opens the review URL.
- Shots: `docs/shots/branch-overrides/` (desktop, 1440x900 and 1280x800,
  light and dark) and `docs/shots/branch-overrides/web/` (browser, same
  sizes and themes). Three states are shown: a branch moved and scaled, a
  branch hidden, and a leaf cluster with the Maple leaf mesh.
