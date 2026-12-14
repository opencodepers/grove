# Forest mode renders

Every image here comes from the software renderer in `src/preview.rs`, drawn
with `cargo run --release --bin render_forest`. The scene is the default tree,
50 instances on a 60 m by 60 m area, scatter seed 2026, jitter 0.6, scale
0.80 to 1.25 and a full turn about Y. The label on each image gives the mode,
the size, the tree count, the triangles and how many trees are at LOD0 to LOD3
and at the billboard level. `T000`, `T050` and `T100` are the wind time in
hundredths of a second.

| File | What it shows |
| --- | --- |
| `forest_lit_1280x720.png` | The whole forest from a high three-quarter view. 50 trees, 201,591 triangles, 47 at LOD2 and 3 at LOD3. |
| `forest_wire_1280x720.png` | The same camera as a wireframe: every triangle edge of every tree, with the same depth test. |
| `forest_lit_1600x900.png` | The same view at 1600x900, to show the render does not depend on the frame size. |
| `forest_wire_1600x900.png` | The same wireframe at 1600x900. |
| `forest_close_lit_1280x720.png` | Eye height at the edge of the forest: 7 trees at LOD1, 43 at LOD2, trunks and crowns in detail. |
| `forest_close_wire_1280x720.png` | The close view as a wireframe: the bark tubes show their rings and the leaf cards their two triangles. |
| `forest_far_lit_1280x720.png` | 140 m to 240 m away: 34 trees at LOD3 and 16 billboards, 68,021 triangles. The billboards are crossed cards that sample the one baked billboard image. |
| `forest_far_lit_2560x1440.png` | The same camera at twice the size, so the leaf silhouette and the colour of the billboard cards can be checked. |
| `forest_wind_t0.0.png` | The wind at 0 s, seen from the wide camera. |
| `forest_wind_t0.5.png` | The same forest at 0.5 s. Every crown has moved. |
| `forest_wind_t1.0.png` | The same forest at 1.0 s. |
| `ui_forest_mode.png` | The real interface in Forest mode: the switch, the scatter controls and the forest stats panel. |

## What is wrong in them

- The leaf cards are flat quads. In the wireframe images a leaf card is a small
  filled quad, because its four edges and two diagonals fill the few pixels it
  covers. The bark of a close tree reads as a wireframe; the leaves read as
  specks.
- Trees at LOD2 and LOD3 keep orphan leaf cards after their twigs are dropped,
  so a few green cards sit in the air away from a branch.
- The lowest bark vertex of a tree is 3.1 cm below y = 0, and the lowest leaf
  card is 12 cm below it. The reason is the base ring: the cap is square to the
  leaning trunk, not to the ground, and a low leaf card hangs past the trunk
  base. No tree floats: every trunk starts at its ground point, and the tool
  reports 0 floating trees.
- The billboards are one baked image shared by every far tree, so they show the
  same crown outline. Only the scale and the turn differ.
- A card is one flat image. Seen from the side it turns away from the eye, so a
  far tree from a low side view is thin. The viewport draws the card with the
  same baked image as the software render and `forest.glb`.

## Numbers for 50 trees

- On screen, at the wide camera: 201,591 triangles, 47 trees at LOD2, 3 at LOD3.
- Export, every tree at LOD0: 535,284 triangles, 50 nodes.
- `examples/export/forest.glb` (LOD0, one mesh per tree): 39,242,308 bytes
  (37.42 MB).
- `examples/export/forest_lod1.glb` (LOD1): 31,272,240 bytes (29.82 MB),
  458,952 triangles.
- `examples/export/forest_shared.glb` (LOD0, one mesh, 50 nodes): 803,964
  bytes (0.77 MB).
- `examples/export/forest.obj` plus its `.mtl`: 78.84 MB.
